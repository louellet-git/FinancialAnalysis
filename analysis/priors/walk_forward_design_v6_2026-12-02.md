# Walk-Forward Test, Design Version 6

**FROZEN, 2026-12-02.** Both design gates passed (this head and Quality and Risk). Section 3b (the float table) governs the
blind table; sections 2 and 3 are the 3-year route, kept for the record; where they differ, section 3b holds. The freeze
rule of version 5 applies: a change before the blind read needs both design gates and makes the blind table "not of
record". The blind read is made once, with `fa dcf walkforward --blind-read-of-record` (PR 426) under this file, after the
code gate of the version 6 harness.


*Author: the Head of Fundamental Research (design owner of M2), 2026-12-02. One page for the two design gates (this
head and Quality and Risk). It changes nothing in the frozen design version 5 (`analysis/priors/walk_forward_design_2026-11-30.md`,
e954025) until both gates pass it. The basis is the validated power page `analysis/priors/walkforward_power_2026-12-02.md`
(PR 422, Quality and Risk PASS-WITH-NOTES): its synthetic rows, variant b (the noise of a company persists from cut to cut,
as the real P50 / price does). No new run was made, and no value of a seen cut (2017 to 2023) chooses anything here.*

## 1. The target: the smallest edge that changes a decision

The decision of the owner: is a sleeve of the cheapest names by the model worth more than an index fund of the same
list? The sleeve costs about 0.3% a year more (a turnover of 1.35 a year at 10 basis points on each traded value), and it
carries a large tracking risk. So an edge below about 1% a year (gross) does not change the decision.

Conversion of a rank correlation to money (an approximation: the factor 1.40 assumes normal scores): the top fifth of a
normal score has a mean z of 1.40, so the excess return of the top fifth over a year is about 1.40 x rho(1 year) x the
cross-section standard deviation of the 1-year excess return. **Measured (condition 1 of the gate):** the standard deviation
of the 1-year excess return of the record points is 0.317 (the mean over the 7 cuts 2017 to 2023: 0.22 to 0.41; store
5db94b0; `fa dcf walkforward-power --return-sd`, PR 425; validated by Quality and Risk, who reproduced it on 2026-12-02; it reads no signal). The power page gives,
for each strength (the Spearman with the 3-year excess), the realised Spearman with the 1-year excess: it is 0.607 times the
strength (0.0303 at 0.05, 0.0487 at 0.08; cell 2,500 x 11, variant b). So the edge a year is about 1.40 x 0.607 x 0.317 x
strength = 0.269 x strength. The 3-year standard deviation is not used: it is 0.78 for 2017 to 2021 and 2.48 for 2022,
where one point has an excess of +3,050% (AppLovin, APP, from 2023-02-28: a real move, not a split error, by the check of Technology), so it is too sensitive to
a few points for this purpose. Several of these tail names (APP among them) joined the S&P 500 after the cut, so the list
of today selects them for their later rise; this is the survivor bias of S, and it widens the 3-year tail; M1 removes it.

| Strength (Spearman with the 3-year excess) | About, a year (top fifth, gross) |
|---:|---:|
| 0.03 (the size measured on the real points) | 0.8% |
| 0.04 | 1.1% |
| 0.045 | 1.2% |
| 0.05 | 1.35% |
| 0.127 (80% power of the test of record, real points) | 3.4% |

**The target (decision of the Head of Staff, 2026-12-02 about 21:14 UTC, under the delegation of the owner: "Please take
ownership of these decisions, think about them."; chiefs/louellet-git/staff/RECORD.md).** The target is a rule: the
top-fifth edge at which the 20-name sleeve beats the equal-weight fund of its list by 1.5 points a year after its cost and
its volatility drag. (An earlier value of 1.2% a year, set at about 21:08 UTC, is replaced.) The number, from the
validated measures:

| Step | Value | Source |
|---|---:|---|
| Volatility drag of the sleeve against the fund: (0.273^2 - 0.217^2) / 2 | 1.37 points a year | S3b report, section 2 (volatility 27.3% and 21.7%) |
| Cost of the sleeve over the fund: 2 x (1.35 - 0.37) x 10 bp | about 0.2 points a year (0.3 as a round upper value) | S3b report (turnover 1.35 and 0.37 a year, one way) |
| Arithmetic edge that the 20 names need: 1.5 + 0.3 + 1.37 | 3.2 points a year | |
| Mean z of the top 20 of about 500 to 575 eligible names (the top 3.5% to 4%), normal scores | 2.16 to 2.23 | the eligible counts of the live command, 2024-2026 |
| Mean z of the top fifth | 1.40 | |
| Edge of the top 20 / edge of the top fifth | 1.54 to 1.59 | |
| **Top-fifth target: 3.2 / 1.54 to 1.59** | **2.0% a year (gross)** | |
| **Rank strength: 2.0 / 26.9** | **0.075** | the conversion above (0.269 x strength) |

As a range (ruling of Quality and Risk, 2026-12-02): the strength is 0.072 to 0.078 (from the ratio 1.54 to 1.59 and the
cost 0.2 to 0.3); 0.075 is the value used. The step from the top fifth to the top 4% assumes that the expected return is
linear in the normal score (an assumption; the Head of Staff's rough range was 1.2 to 1.7 times, and 1.54 to 1.59 is
inside it). The drag and the volatilities come from the in-sample S3b backtest on survivors. The floor is read from the
5-cut cell at 0.075 and 90% power, and checked at 0.072. The power asked at the target is 90% (room for
the noise of the price proxy), on the 5-cut cell of section 3b. The test of record could see only an edge of about 3.4%
a year.

**What a pass and a fail mean at this target.** A pass of V1 means that the signal has information about later returns;
it does not measure the size of the edge, so it does not show that the sleeve beats the fund. A fail at 90% power means
that an edge as large as the target is unlikely: if the top fifth had 2.0% a year, the test would pass in 9 of 10 cases,
so a fail is evidence that the sleeve does not beat the fund by 1.5 points a year after its cost and drag.

## 2. The candidates

Power at the grid strength 0.05 (1.35% a year; variant b, Wilson 95% interval, 200 simulations), from the power page:

| Candidate | Data | Power at 0.05 | 80% strength | Data cost |
|---|---|---:|---:|---|
| A. Version 5 as frozen (V1 + V2 + V3 all pass), 2,500 names x 11 cuts | M1 + M3 | 49.5% [42.6, 56.4] | 0.070 | M1 and M3 (free; below) |
| B. V1 alone decides (V2 and V3 on their own lines), 2,500 names x 11 cuts | M1 + M3 | 95.0% [91.0, 97.3] | 0.040 | M1 and M3 |
| C. V1 alone decides, 1,500 names x 11 cuts | M1 + M3 | 84.5% [78.8, 88.9] | 0.047 | M1 and M3 |
| D. V1 alone decides, the S&P 500 only (340 names x 11 cuts) | M3 only | 34.5% [28.3, 41.3] | 0.098 | M3 only |

Why A fails: the bottleneck is V3 against the free cash flow yield (52% at 0.05). The free cash flow yield correlates
with the return at about the same small size as the signal, so "beats the rival" needs a much larger edge than "has
information". Earnings yield and book to price correlate negatively with the return on these years, so V3 against them
passes even at strength 0 (71% and 98.5%): V3 is not a useful pass rule here. V2 (the top fifth at 1 year) alone has
91.5% at 0.05; it measures the same edge as V1 with less power.

Data: no data is bought (the word of the owner, 2026-11-30: we find a way without a purchase). The free route:
- **Names (M1, free).** The SEC filers with XBRL facts on each date, also the companies that left later; the free price
  sources of the store, and the Tiingo free key when the owner adds it; the exit rule of M5 for a company whose last
  prices are missing. The number of names with a model and a price in each cut is not yet measured: Technology measures
  it on the free sources.
- **Cuts (M3, free, a build).** The blind cuts before 2014 need the parser of the 2001 to 2008 filings (the EX-27 data
  has no cash flow) and free prices back to those years. Without M3 the blind cuts come only from the future, one a year,
  and 7 blind cuts with a 3-year return are about 10 years away.

What each free size can see with V1 alone (variant b, 80% power; the money column uses the conversion of section 1):

| Free size reached (names with a model and a price, blind cuts with a 3-year return) | 80% strength | About, a year (top fifth, gross) | Sees the target of 1.2% a year |
|---|---:|---:|---|
| 2,500 x 11 (cell B) | 0.040 | 1.1% | yes |
| 1,500 x 11 (cell C) | 0.047 | 1.3% | nearly: it sees 1.3% a year |
| 2,500 x 7 | 0.047 | 1.3% | nearly: it sees 1.3% a year |
| 1,500 x 7 | 0.073 | 2.0% | no: it sees 2.0% a year |
| 340 x 11 (the S&P 500 only) | 0.098 | 2.6% | no: it sees 2.6% a year |
| no M3 (future cuts only) | - | - | no answer for about 10 years |

**The free size measured by Technology (2026-12-02, an estimate, about +/- 30%; an estimate, not a validated count).** The limit is the
prices, not the facts. The store has no price before 2016-11 for any name and no price for a company that left. So with
the free sources in use today, the blind table has 0 points with a return. If free prices come (the Tiingo free key: about
10 months for 5,000 names at 500 symbols a month; that its free plan has the companies that left is not tested, and one
request tests it), the XBRL facts give blind cuts from 2010 (their 3-year returns end in 2013 to 2016). The model needs 3
fiscal years with revenue filed by the cut (`Rules::min_years`; the "5 years" of the power plan, section 3, was a cautious
reading, not a rule of the code). Measured on the survivors (Technology, `fa dcf walkforward --cuts 2009..2016`, counts
only, no price, so no verdict value): companies with 3 years of facts are 18 (2009), 240 (2010), 364 to 408 (2011 to
2013), against 442 in 2017. Estimated names with a model in the full universe: about 0 to 50 (2009), 600 to 900 (2010),
1,500 to 2,000 (2011), 2,500 to 3,000 (2012), 2,800 to 3,300 (2013). So even with free prices, the free blind table has
3 cuts with 1,500 names or more (2011 to 2013), or 4 with cut 2010. With 3-year windows that overlap, the power page
gives "not computable" for 3 cuts; no cell of 4 or 5 cuts was run. Cuts before 2009 need M3 (2001 to 2006: a parser of the
10-K tables, about 1 to 2 weeks, and free prices back to those years; 2007 and 2008 only from the comparatives of
survivors, so biased). After that, the blind table grows by one cut a year.

**With the float route of section 3b (free, chosen by the Head of Staff), a 1-year test of 6 cuts sees the target of 1.2%
a year at about 1,500 names a cut. The blind table has 5 cuts (section 3b, item 3); its power is read from a 5-cut cell.** The rest of this section is the 3-year route, kept for
the record.

So the choice for the owner was: build M1 and M3 on free sources and reach about 2,500 names x 11 cuts to see 1.2% a year
(1,500 x 11 or 2,500 x 7 see 1.3% a year); or accept a larger target (2.0% or 2.6% a year) with a smaller free size; or
have no answer from the backtest. The size floor of section 3 follows the size that the free sources reach and the target that the owner names.

## 3. The proposal

1. **Candidate B.** V1 alone decides "the signal has information": the TOTAL of the blind table is S, P, H, B and V1.
   What a V1 PASS means, in the first lines of the blind page and here: "the signal has information about later returns
   (an equal-weight-excess rank correlation); it does not show that the model adds over a simple ratio (V3; power about
   52% against the free cash flow yield at the target) and it is not a proof of a money edge (the cost and the tracking
   risk)". The factor-exposure report row stays beside it.
2. **V2 and V3 stay on the page** with their frozen rules and their own verdict lines, outside the TOTAL. V3 is the
   claim "the model adds over the rival"; its line prints its power at the table size (rough, MAJ-1 of the power page).
3. **A size floor.** The blind table decides only when its size (names with a model in each cut, and cuts with a 3-year
   return, both in every blind table) is a cell of the power page whose V1 80% strength is at or below the target
   strength. The floor is set from the power page and from the target of section 1 only. At the proposed target (1.2% a
   year, strength 0.045) the floor was 2,500 names x 11 cuts (80% at 0.040). For the float table, the floor is read from the
   5-cut cell of section 3b at the target strength 0.075 and 90% power, checked at 0.072. A table below the floor prints "under the size floor; it does not decide", and
   no verdict line of V1 is printed as a decision.
4. **No other change.** The statistics, the placebo rules, the critical values, condition 8 and the stop rule of H stay
   as frozen in version 5. The V1-alone TOTAL needs no new critical value. The fixture tests of condition 8 stay as in
   version 5: the joint V1 rate in 1% to 9% of 1,000 seeds, each V1 condition alone in 2% to 8%.
5. **Version count and labels.** Version 6 is the fourth change after a seen result (the trigger was the power study, which
   followed the seen FAIL). The count of variants goes up by one. The seen table (2017 to 2023) keeps its version 5
   verdicts of record and is never judged again under version 6. Version 6 governs only the blind table. When both gates
   close, the freeze rule of version 5 applies to version 6.

## 3b. Cuts on the float dates (the free price route)

The Head of Staff chose a free price route (Technology; validated by Quality and Risk with the limits of items 4 to 7): a price proxy from the cover of each 10-K, the
public float (at the end of the second fiscal quarter) divided by the cover share count. It also covers the companies
that left, for as long as they filed. On the survivors, its returns follow the real returns closely. Proposal for the
blind table:

1. **The point (corrected after the verdict of Quality and Risk, 2026-12-02).** The proxy of a float date t is public only
   in the 10-K filed after t (about 237 days later), so it is never a price at decision time; it is an outcome, or old
   public information. The decision date is the filing date f of a 10-K. The signal at f is the P50 a share of the model
   from the facts filed by f, divided by the last proxy that is public at f (the float date t0 printed in that 10-K,
   about 8 months before f). The return is from the next float date t1 (about 4 months after f) to the float date after
   it, t2 (1 year), or 3 years after t1 (3 years). So the signal uses only what is public at f, and the return starts
   after f. Only rank statistics use the proxy (V1 ranks inside each cut).
2. **The date groups.** Companies with different fiscal years have different float dates. A cut is a calendar year of
   start dates t1; the excess return of a point is its return less the equal weight of the points with a start date in
   the same calendar month (the same window). A month group needs at least 30 points; a smaller group joins its calendar
   quarter. The page prints the size of each group (most filers share the June float date; other months can be small). The rank correlation of V1 is taken inside each cut, as frozen.
3. **The 1-year window decides.** The 1-year windows of successive float dates do not overlap. The blind table is the
   start dates t1 whose 1-year window ends on or before 2016-12-31: the frozen design says that the years 2017 to 2026
   were seen when the defaults were chosen, and a cut whose returns reach into the seen years is not blind (ruling of
   Quality and Risk, 2026-12-01; condition 1 of the gate of 3b). With the 3-year history rule, the blind table is the
   start dates 2011 to 2015: 5 cuts of about 1,500 to 3,000 names. A start date in 2016 (most December filers: 2016-06-30)
   is not blind. The 3-year window gives only the float dates 2011
   to 2014 (4 cuts that overlap), so it is printed but does not decide. The disclosure below on cut 2011 applies.
4. **The survival before the point.** The proxy at t is printed in the 10-K filed after t (about 8 months later), so a
   company that stops filing in those months has no point at t. Measured (Technology, PR 427, a sample of 180 filers a
   year, float dates 2009 to 2016; the shares validated by Quality and Risk): 83% to 93% of the living companies have a float at t; 5% to 17%
   have no point. The page prints the count for each cut.
5. **The last return of a company that left.** When a company stops filing before the end of its window, its last return
   is not observed. Measured (same sample): no float at t + 1 year for 12.2% of the points (8.5% with a listing sign),
   at t + 3 years for 29.7% (21.5% with a listing sign); these shares are validated. The classes of the exits are validated after the fix of Technology (PR 427, Quality and
   Risk PASS, 2026-12-02): of the listed 3-year exits, merger 100 of 142 (70.4%; an upper bound), Form 25 only 23 (16.2%),
   failure 4 (2.8%), the rest other. These classes set the two bounds (known limits of the class rule: the acquirer also
   files item 2.01, and an item filed before the last 10-K is not counted). The test runs twice: a low bound (-100% for a failure
   exit, and the M5 evidence for a merger exit) and a high bound (the M5 evidence for every exit). V1 decides only if both
   runs give the same verdict; else the page prints "not decided: the exits decide".
6. **The level bias of the proxy.** The float leaves out the shares of affiliates, so the proxy is below the real price by
   the affiliate share (more for small and controlled companies). The value / price signal is then too high for these
   companies. Measured on the float dates 2017 to 2023, where real closes exist (Technology, PR 428; a data check, no
   signal; validated by Quality and Risk for these years only, not for 2008 to 2016 and not for the companies that left): proxy / close has a median of 0.986 (10th percentile 0.69, 90th 1.01); its change from
   one year to the next (in logs) has a median of 0.000 (10th percentile -0.033, 90th +0.052), and 81% of the changes are
   inside 5%. The Spearman of the proxy returns with the real returns is 0.94 (1 year) and 0.95 (3 years); this tests the
   quality of the data (the float is shares x price), not information. So the return is good; the level is low in a tail of small floats and affiliates, and stable. The decision runs on all points; a
   second V1 line, on the points with a float at or above the median of their cut (known at t), is printed beside it as a
   description, not a decision. The filings alone cannot correct the level (the non-affiliate share count needs the real
   price). The test of the bias, fixed now, before any value is seen: on the float dates 2017 to 2023, where closes exist,
   the Spearman inside each cut between the two signals P50 / proxy and P50 / close (no return is read). If its mean over
   the cuts is 0.95 or more, the proxy signal stands. If it is below 0.95, the gates decide the remedy (for example V1
   inside groups of float size) before the blind read.
   **Result (Technology, 2026-12-02, after the threshold was fixed in this text at commit afafcc4; seen cuts only; no
   return read; not yet validated):** the mean Spearman is 0.949 (0.937 to 0.963 by year); 27% of the companies move more
   than 5 percentile points and 12% more than 10. 0.949 is below 0.95, so the rule applies and the gates decide the remedy.
   Proposed remedy: V1 uses the rank of the signal inside groups of float size (thirds of the float at the decision date f,
   inside each cut), and the placebo shuffles inside the same groups. The bias sits in the small floats, so a rank inside a
   float group compares companies with a similar bias. The plain V1 line is printed beside it as a description.
   **The test of the remedy (fixed here before its number is computed; accepted in principle by Quality and Risk,
   2026-12-02).** The remedy must cure the measured problem. The steps, in this order, stop at the first that passes:
   - Step 1, ranks inside float thirds: the same level test (the Spearman between P50 / proxy and P50 / close, float dates
     2017 to 2023, seen cuts, no return) computed inside each float third of each cut; the mean over the thirds, then
     the mean over the cuts. If it is 0.95 or more, V1 inside float thirds is the remedy.
   - Step 2, the two upper float thirds only: the plain level test on the points of the two upper float thirds of each
     cut (the bias sits in the small floats); the mean over the cuts. If it is 0.95 or more, V1 on the two upper thirds
     (plain ranks) is the remedy, and the floor is read again for two thirds of the names.
   - Step 3: if neither passes, the float table does not decide. Its V1 is printed as a description, and a decision needs
     real prices (the Tiingo route).
   The power of the chosen remedy is checked on the 5-cut cell before the freeze. No step reads a return or a blind cut.
   **Result (Technology, 2026-12-02; float dates 2017 to 2023, seen cuts, no return; thirds by the float of the row; not
   yet validated):** step 1 (inside each float third) has a mean of 0.9447, below 0.95, so it fails. Step 2 (plain ranks
   on the two upper float thirds) has a mean of 0.9572 (by year 0.957, 0.940, 0.968, 0.970, 0.973, 0.941, 0.951), so it
   passes; the cover count gives 0.9461 and 0.9590. The lower float third is the weak one (0.89 to 0.94). **So the remedy
   is step 2: V1 on the points of the two upper float thirds of each cut (the float printed in the 10-K filed by f),
   with plain ranks, and the placebo shuffles inside the same points.** The plain V1 on all points is printed as a
   description, and so is V1 on the lower float third. The blind table and its claim cover only the two upper float
   thirds of each cut (a selection by the float printed by f, known at the decision date). The floor is the count of
   names in those two thirds, read again on the 5-cut cell with 1,000 and 2,000 names. **The step-2 power (Technology,
   2026-12-02; synthetic; 5 cuts; V1 on 1-year windows; variant b; rank persistence 0.05 to 0.3; not yet validated):** at
   0.075, V1 has 93.0% to 95.0% power with 1,000 names and 99.5% to 100% with 2,000; 90% power at 0.069 to 0.071 (1,000
   names) and 0.045 to 0.053 (2,000). **So the floor of the blind table is 1,000 names in the two upper float thirds of
   each of the 5 cuts** (about 1,500 listed names with a model before the selection): 90% power is reached below the low
   end of the target range (0.072), with a margin of about one Monte Carlo error (+/-0.005 for a 90% line). V1 is a
   conjunction, so its size is about 1% in every cell; the power is conservative against a 5% test. Validated by Quality
   and Risk (PR 438, PASS-WITH-NOTES, 2026-12-02); step 2 decided by Quality and Risk on the validated level numbers (PR
   436: plain 0.94926; step 1 0.9447; step 2 0.9572).
   **Disclosure 1.** The step rule (commit 993f079, 21:42 UTC) was written after the plain level number and after the
   float-size pattern of `fa dcf float-proxy check` (code 2bb24a7, run at 21:30 UTC) were seen. The threshold 0.95 was
   earlier (commit afafcc4). So the choice of the two upper float thirds is a data-quality choice made after a look at
   data-quality numbers. No return and no blind cut was seen, so it cannot bias the blind V1; but it is not a
   pre-registered choice.
   **Disclosure 2.** Step 2 passes by 0.007, with a sampling error of 0.005 to 0.007 (bootstrap: P(mean >= 0.95) 85% to
   93%; the years 2018 and 2022 are below 0.95), on survivors, on seen cuts, with the proxy validated for 2017 to 2023
   only. The plain mean 0.94926 is 0.0007 below 0.95 (about 0.2 standard errors); the data cannot tell it from 0.95, but
   the rule is a hard line.
7. **The power.** Measured on synthetic data (Technology; the frozen V1 with 3 lags, 1-year windows that do not overlap,
   6 cuts, variant b, the rank persistence run at 0.05 and 0.3): V1 reaches 80% power at a strength of 0.041 to 0.045
   with 1,500 names a cut (reproduced and validated by Quality and Risk as an upper bound: 3 lags keep the size and are
   conservative) and 0.029 to 0.036 with 3,000 names (not reproduced). V1 only: the 1-year numbers of V2 and V3 are not
   used. The 5-cut cell (Technology, 2026-12-02; synthetic; V1 with 3 lags; not yet validated): at the target strength
   0.075, V1 has 97.5% to 99.5% power with 1,500 names and 99.5% to 100% with 3,000 (rank persistence 0.3 to 0.05); 90%
   power at 0.049 to 0.059 (1,500 names) and 0.039 to 0.048 (3,000 names). This is the plain V1 on all points; the remedy
   of item 6 (step 2) changes the points, and its own cell sets the floor (item 6). The target of 1.2% a year is a strength
   of 0.045. The floor of the float table is read from the 5-cut cell below when the owner names the target. Before the blind read, the exact form (1 lag,
   the inputs matched on 1-year returns, about half a day of work) is run, and the floor is checked against it.
8. **One return method.** Every return in the float table is a proxy return, for the companies that stayed and for those
   that left. The close enters only as a control row (the same V1 on the survivors with closes, printed, not a decision). The
   control row is computed only inside the logged blind read of record, never before it.
9. **The blind read.** The blind read of the float table is made once, with the logged flag of `fa dcf walkforward`
   (`--blind-read-of-record`, PR 426) under the version 6 design file, after both gates close. Until then, any look at
   these cuts uses `--counts-only`.

**Disclosure (2026-12-02).** To count the reach of the XBRL cuts, Technology ran `fa dcf walkforward --cuts 2009..2016`
on the survivors and read the page with one search for the count rows. The search also showed three lines that are not
counts: the revenue band rows (B) of cut 2011 (T+1: 181 companies, 7.2% / 85.6% / 7.2%, FAIL; T+2: ok), the header of the
valuation classes, and the H placebo line of the run (mean of the 500 placebo means -0.0030, PASS). No V1, V2 or V3 row
was read; the page is deleted. H uses shuffled scores and carries no information of the signal. The B row of cut 2011 is
seen: if cut 2011 is part of a blind table, its B row is marked "seen 2026-12-02" and B of that table is not blind. From
now on, a look at cuts before 2017 uses an option that prints the counts only (`--counts-only`, enforced by the code).

## 4. Without M1 and M3: the paper record cannot decide either

If M1 and M3 are not built to the floor, the backtest cannot prove or reject the model at the target. The only other evidence is the paper
record of the sleeve. Its excess over the benchmark has a tracking error of about 11% a year (the monthly excess of the
S3b backtest: 0.74% a month with a Newey-West t of 2.35 over 105 months, so a standard deviation of about 3.2% a month).
To see an edge with a t of 2, the record needs about (2 x 11% / edge)^2 years: about 480 years for 1% a year, 120 years
for 2% a year, and 19 years for 5% a year. **The paper record can only show a large edge (5% a year or more) within the
working life of the owner.** It is a check of the process (the orders, the data checks, the costs), not a test of the
model.

## 5. What the gates must check

- The power numbers of section 2 equal the power page (variant b rows, strength 0.050).
- The money conversion of section 1 (the 1.40 factor and the two standard deviations are approximations; the gates may
  ask for the measured standard deviation of the 1-year and 3-year excess returns of the record points, which reads no
  signal).
- Condition 8 for V1 alone (the code gate of M2 measured 1.9% for the joint V1 at 1,000 seeds).
- The size floor and the target come from the power page and the decision of section 1 only, not from a seen result.
- Limits: the cells with 1,500 and 2,500 names are matched to the S&P 500 survivors of 2017 to 2023, not to the M3 cuts
  (with the 2008 crash and a lower presence); the V3 columns are rough. The tracking error of section 4 comes from an
  in-sample backtest on survivors.

## Amendment 1 (2026-12-03, before the blind read; for both design gates)

**Cause, counts only.** The counts of the harness (Technology, PR 444; counts only, no outcome, no V, B or H row) give the
names in the two upper float thirds for each start year: 2011: 462; 2012: 1,406; 2013: 1,437; 2014: 1,340; 2015: 1,288.
Cut 2011 is under the floor of 1,000 names (the XBRL phase-in: 1,349 candidates before the universe rule).

**Change.** The blind table is the start dates 2012 to 2015: 4 cuts. Cut 2011 is printed with the words "under the size
floor; it does not decide", as a description. The floor stays 1,000 names in the two upper float thirds of each cut.

**Power, rule fixed before its number.** One synthetic cell of 4 cuts (V1 on 1-year windows, variant b, the two rank
persistences, the same form as the 5-cut cell) at 1,000 names and at 1,288 names (the smallest of the four cuts). If 90%
power is reached at a strength of 0.072 or less (the low end of the target range) with 1,000 names, the amendment stands
with the floor of 1,000. If not, the floor rises to the smallest count at which 90% power is reached at 0.072 or less;
if 1,288 names do not reach it, the 4-cut table does not decide and the page says so. The cell keeps the frozen V1 form (3 Newey-West
lags in the statistic and in the placebo). With 4 cut points, the critical values come from the placebo, so the size
stays controlled, and the power is what the cell measures; the page says so. The power cells of this amendment use 1,000 simulations; the 200-simulation
cells are noise and are not read (at 200 simulations, 1,288 x 4 at persistence 0.3 gave 86.5% at 0.075 and 1,283 x 4
gave 93.5%, a difference of about 2.5 standard errors). Both reads use the 1,000-simulation cells: the floor rule
above (90% at 0.072 or less), and the decision rule below (90% at 0.075 in the cell that the calibration reads).

**The counts of the floor check.** The floor is checked on the counts printed again after the fix of the decision-side
price_jump filter (A-205: on the decision side, only the earlier neighbour row; no row filed after f). The page also
prints the model refusals split by reason (counts only), because a refusal rate of about 40% is a selection.

**Disclosure.** The cut set changed after the counts of the harness were seen (counts only; no return, no outcome, no
verdict row). The log key of the blind read is the blob of this file after this amendment.

**Result of the power rule (Technology, 2026-12-03; synthetic only; frozen V1 form with 3 lags; not yet validated).**
4 cuts, V1 on 1-year windows, variant b:

| Names a cut | Rank persistence | Power at 0.075 | 80% strength | 90% strength | Size |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 0.05 | 93.0% | 0.061 | 0.072 | 1.5% |
| 1,000 | 0.3 | 86.5% | 0.070 | 0.082 | 1.0% |
| 1,288 | 0.05 | 96.0% | 0.056 | 0.066 | 5.0% |
| 1,288 | 0.3 | 86.5% | 0.068 | 0.081 | 3.5% |

The rank persistence is a convention of the power page, and both values are read. With 0.3, neither 1,000 nor 1,288
names reach 90% power at 0.072 or less. **So, by the rule fixed above, the 4-cut table does not decide at 90% power.**
The rule is not changed here. A change of the power asked (the Head of Staff set 90%) or a calibration of the rank
persistence of 1-year returns on the seen years (it reads returns but no signal) is a new decision for the Head of Staff
and both gates, disclosed as made after this synthetic cell (no outcome). With 80% power, all four cells reach it at
0.070 or less.

**Counts after the fixes of Quality and Risk (Technology, 2026-12-03; counts only).** In the two upper float thirds, start
years 2011 to 2015: 463, 1,412, 1,434, 1,338, 1,283. Model refusals by reason (all points of the cut): "history too
short" 66, 941, 554, 504, 527; "no fixed point of the equity weight" 109, 138, 573, 763, 878; "missing capex" 27 to 119;
"missing shares_diluted" 17 to 108; "no table cell" 109 in 2011 and about 0 after. **Selection:** the refusals for the
equity weight grow from 2013 to 2015, so the blind table holds fewer of the companies whose equity value has no fixed
point (mostly companies with a large debt against a small equity value). The claim of the table covers only the
companies that the model values.

**Decision of the Head of Staff (2026-12-03, about 03:09 UTC, under the owner's word of 2026-12-02 21:14 UTC; made after
the synthetic 4-cut cell, with no outcome seen; it holds only if Quality and Risk validates the numbers).**
1. **Calibration of the rank persistence (fixed here before its number).** Measure on the seen years (start years 2017
   to 2023; proxy returns as in the float table; returns only, no signal): the Spearman of the 1-year excess return of the
   same companies between adjacent start years, the mean over the pairs. Reading rule: at 0.05 or less, read the cell at
   0.05; above 0.05 and at 0.3 or less, read the cell at 0.3 (the worse of the two); above 0.3, run one synthetic cell at
   the measured value and read it. The calibration is a match, as in amendment 6 of the power plan: the rank
   persistence of the synthetic panel is a parameter, and the measured Spearman is a statistic. The same statistic is
   computed the same way on the seen-year proxy returns and on the synthetic panel, and the fixed search sets the input;
   the page prints the real value, the matched value, the input and the residual. The rule above reads the input. The
   calibration reads returns only on the seen years (float dates 2017 to 2023), with the decision-side filter and the
   outcome rules of the harness; the guard refuses any blind cut, and a test shows that no signal is read.
2. If the cell that is read gives 90% power at 0.075 with the counts of the 4 cuts, the design stays as frozen with 4
   cuts.
3. If not, the 90% stays and the claim moves: the target does not enter the pass rule; it only says what a fail means.
   The test runs. A fail is stated at the strength s90 that has 90% power in the cell that was read. **The sentence for
   a fail, fixed before the read:** "V1 failed. If the top fifth had an edge of 26.9 x s90 percent a year or more (at s90
   = 0.082: about 2.2% a year, a sleeve advantage of about 1.8 points a year after cost and drag), the test would have
   passed in 9 of 10 cases; so an edge of that size is unlikely." No 80% option.
4. "No decision" (option a) is not used while items 1 to 3 give a test that decides.
5. **Before the read: the refusals for the equity weight.** The page prints, for each cut, the share of the points
   refused for "no fixed point of the equity weight" (split: non-positive equity value, no convergence), and shows that
   the refusal uses no price and no fact filed after f. The model uses the default beta in all years (`run_model` gives
   no market index), so the beta is the same in the seen and the blind years; the page says so in these words.
   (Corrected 2026-12-03, before the read, finding F4 of Quality and Risk: the earlier sentence "The default beta makes the
   signal coarser in the blind years than in the seen years" was false. The log key of the blind read is the blob of this
   file after this correction.) A test shows that the fixed point reads no price after f and no fact filed
   after f. If the share rises for a reason that is a defect, that is a finding before the read.

## Result of the 1,000-simulation cells (2026-12-03; an addition, no change of a rule)

**This paragraph supersedes the 4-cut table above ("not yet validated") and its words "the 4-cut table does not decide
at 90% power".** Those numbers used 200 simulations; by the rule of this amendment they are noise and are not read.

The 1,000-simulation cells (Technology; reproduced exactly by Quality and Risk on 05116ef, VALIDATED), 4 cuts, V1 on
1-year windows, variant b, frozen V1 form with 3 lags:

| Names a cut | Rank persistence | Power at 0.072 | Power at 0.075 | 90% strength |
|---:|---:|---:|---:|---:|
| 1,000 | 0.3 | - | 85.3% [83.0, 87.4] | 0.083 |
| 1,000 | 0.05 | - | 91.6% | 0.073 |
| 1,283 | 0.3 | 90.7% [88.7, 92.3] | 92.6% [90.8, 94.1] | 0.071 |
| 1,283 | 0.05 | - | 97.3% | 0.063 |

Sizes 1.2% to 2.0%. **Reading by the frozen rules.** The floor rule: 1,000 names do not reach 90% at 0.072, so the floor
rises to the smallest count that does; the counted minimum after the fixes, 1,283 names, reaches 90.7% at 0.072 (a small
margin). The rule text above says "1,288"; it was written before the fixes moved the counted minimum to 1,283, and the
cell was run at the counted minimum. The decision rule: at 1,283 names, 90% holds at the target 0.075 with either rank
persistence (92.6% and 97.3%). So the 4-cut table decides at the target with at least 90% power, whichever cell the
calibration reads; if it reads above 0.3, a new cell decides, gated by Quality and Risk.

**A recount before the read (a rule, fixed now; decision of the Head of Staff, 2026-12-03).** The floor is 1,283 names,
and the 2015 cut has 1,283 names: the margin in names is zero. If a later fix of the harness changes the smallest count of
the four cuts, the 1,000-simulation cell is run again at the new smallest count, and Quality and Risk validates it before
the read. If it gives less than 90% at 0.072, the page says so, and item 3 of the decision of the Head of Staff applies
(the 90% stays; the claim moves to the strength with 90% power). No read is made while a cut is under the floor without
this step.

**Log key.** The key of the blind read is the blob of this file. This addition changes the blob, so the key is the blob
after this addition is merged (the blind read has not been made; no earlier key was used).

## Amendment 2 (2026-12-03, before any new power run and before the blind read; for both design gates)

**Cause (synthetic only; no outcome).** The F7 fix of the scale filter (Technology, 75476b1) removed one point in each
blind cut, so the smallest count is 1,282. The recount at 1,282 names (one panel; rank persistence 0.3; variant b;
500 persistent placebo runs) gave 85.0% at 0.072 and 87.3% at 0.075, against 90.7% and 92.6% at 1,283 names; the V1
critical value moved from 5.255 to 6.368. The intervals do not overlap. So a single synthetic panel, with its own
critical values from 500 placebo runs, does not measure the power to the precision that the 90% rule needs; the noise of
the panel and of the critical value is not in the Wilson interval (finding of Quality and Risk, who records that its
validation of the 1,283 cell checked reproduction, not precision).

**Choice of the design owner (remedy B of Quality and Risk), fixed here before the run and governing in both
directions.**
1. The power of a cell is the mean over K = 10 independent synthetic panels (panel seeds 1 to 10), each with its own
   critical values.
2. The critical value of V1 is the larger of the in-cut and the persistent 95th percentile, and both are noisy (in-cut
   5.119 at 1,283 names against 4.49 at 1,282, from 500 runs). So each comes from N in-cut and N persistent placebo runs
   (in place of 500 each), and the real blind test uses the same counts. This holds for each V1 form that enters the pass
   rule (the mean, the Newey-West t and the cluster t each have their own critical value, in-cut and persistent). The
   rule for N, fixed now: N is the smallest count on the grid 500, 1,000, 2,000, 3,000, 5,000 at which the bootstrap
   standard error of each of these 95th percentiles is under 2% of its value (bootstrap: 1,000 resamples, seed 7); the
   maximum is N = 5,000 (the cost limit). N is measured on the synthetic panels only (1,282 names x 4 cuts, rank
   persistence 0.3, panel seeds 1 to 10, no signal), and the largest N that the 10 panels need is used. No placebo is
   computed on the blind points to choose N (the blind-cut guard allows counts only). The real blind test then uses
   that N, already fixed, for the critical values of V1, so the power describes the test that is read.
3. 1,000 simulations for each panel.
4. The page prints the mean power, its spread over the 10 panels and its standard error.
5. The read: the mean at 0.072 (the floor) and at 0.075 (the decision) against 90%, at the counts after the F7 fix
   (smallest 1,282), rank persistence 0.3 (the cell that the calibration reads), variant b (the noise of a company
   persists, as the real P50 / price does; it decides, as frozen in the power plan; variant a is printed as a bound and
   is not read). If the floor or the decision fails,
   item 3 of the decision of the Head of Staff applies with the s90 of the mean curve (the 90% stays; the claim moves).
   No further remedy.
6. The single-panel cells (1,283 and 1,282) are both shown as noise and are not read; the result paragraph of the
   1,000-simulation cells above is superseded by this amendment for the read.
7. Two runs, in this order, each gated by Quality and Risk: the N run (item 2), then one K-panel run of the cell; no
   other run, seed or count.

**Disclosure.** This remedy was chosen after the recount at 1,282 names failed the 90% line (synthetic only, no
outcome). It is a more precise measure, not a new threshold; it is fixed before its run and governs whatever the result.
Remedy A (apply item 3 now, on the one-panel 1,282 cell, s90 0.080) was the other choice that passed the gate. The
single-panel cells at 1,283 and 1,282 names are both noise and are not read. The validation of the 1,283 cell by Quality
and Risk checked that the numbers reproduce, not that the measure was precise enough. The panel also changes with the
count (one random stream for all names), so a single panel with a stable critical value would still depend on that one
panel; hence the mean over K panels. The log
key of the blind read is the blob of this file after this amendment.

## Amendment 3 (2026-12-03, before the blind read; two points that the text did not decide, found at the harness code gate)

**(a) The two bounds for every exit class.** Section 3b, item 5 named the bounds for a failure and a merger only. The
full rule, for the last return of a point whose company left before the end of its window:

| Exit class | Low bound | High bound | Source |
|---|---|---|---|
| Merger (item 2.01) | -30% (the M5 failure value) | +2% (the M5 merger value) | the M5 table |
| Form 25 only (delisting) | -100% | 0% (the M5 "other" value) | the M5 table |
| Failure (8-K item 1.03, revoked) | -100% | -30% (the M5 failure value) | the M5 table |
| Other (Form 15 deregistration, no exit form: move, liquidation, going private) | -100% | 0% (the M5 "other" value) | the M5 table |

The return is from the last proxy before the exit. The harness has no reader for the deal price of a merger, so no deal
price is read; the page says "the deal price is not read; every merger takes the bounds of the table". A merger seldom
closes far below the last price before it (a buyer pays a premium), so its low bound is the M5 failure value (-30%), not
-100%; a -100% low bound for about 70% of the exits would put most mergers at the bottom of the return ranks and make the
two runs disagree for a reason that is not in the data. Every other class takes the worst case (-100%) as its low bound.
The classes of PR 427 map as follows: Acquired (item 2.01) to merger; Failed (item 1.03) to failure; Delisted (Form 25)
to Form 25 only; Deregistered (Form 15) and NoExitForm to other. The two bounds exist so that the
verdict is robust: V1 decides only if both runs give the same verdict (section 3b, item 5).

**(b) The S condition (survivorship) of the blind table.** S passes only when both hold for each blind cut:
1. the candidate list of the cut is the SEC filer list of that date, by CIK, committed before any blind computation (it
   is not a list of the tickers of today);
2. at least 10% of the candidates of the cut have no ticker today (a list of survivors would have 0%).
The 10% line is fixed here before the share is computed. The page prints the share for each cut.

**Disclosure.** Both points were found at the harness code gate (2026-12-03) because the code had to choose a value;
they are fixed here before any blind read. The log key of the blind read is the blob of this file after this amendment.

## Amendment 4 (2026-12-03, before the N run and the K-panel run; ruling of Quality and Risk at the harness code gate)

**Cause.** The floor counts the names with a model and a proxy, but V1 runs only on the points that the read can use. The
power must describe the test that is read, so the power cell uses the count of V1, not the floor count.

1. **The names per cut of the power cell** = the smallest blind floor count (1,282) times the lowest share, over the seen
   start years 2017 to 2023, of the floor points that the read would use, rounded down. A point is used when it has a
   1-year proxy return, or an exit return under the bounds of amendment 3, and no split flag. Technology prints the share
   for each seen year (seen data, counts only); the lowest share and the resulting count are written into this file before
   the N run.
2. **No count of usable blind points before the read.** Whether a later row exists is outcome-side information. The read
   page prints the real count of V1 for each blind cut.
3. **The fixed sentence.** If the real count of V1 in a blind cut is under the count of the power cell, the page says:
   "The power was computed for n = X; the read has n = Y." The verdict rules do not change.

**Disclosure.** Found at the harness code gate (2026-12-03), before any power run under amendment 2 and before any blind
read. The log key of the blind read is the blob of this file after this amendment.

## Amendment 5 (2026-12-03, before the blind read; finding G3 of the point-in-time review of Quality and Risk)

**Cause (dates and counts only, no return).** The listing sign of the universe rule had no date: the code accepted a
Form 8-A12B, 25, 25-NSE or 15-12B filed at any date, and a ticker folder or an exchange of today. Example: CIK 2034 was
in the 2012 cut because of an 8-A12B filed in 2018. Points that stay listed, blind cuts 2012 / 2013 / 2014 / 2015:
listing evidence dated on or before f: 1,843 / 1,966 / 2,083 / 2,212; listed now only: 1,316 / 1,392 / 1,449 / 1,514;
an 8-A12B after f only: 122 / 157 / 167 / 171; a further 792 to 1,093 points have a Form 25 or 15-12B after f. This
selected points by their later fate.

**The dated rule (the only rule).** Take the forms 8-A12B, 25, 25-NSE and 15-12B of the company filed on or before f.
The point is listed at f only if the latest of them is an 8-A12B. An 8-A12B/A neither starts nor ends a listing. The
filing list gives the form type only, not the class of the security: any 8-A12B counts, and a 25, 25-NSE or 15-12B ends
the listing whatever its class. Both errors depend only on filings by f, so they do not depend on the later fate. A form
filed after f, a ticker folder of today and an exchange of today do not count. A Form 25 or 15-12B after f shows a
listing at some date, but not at f, so it does not count either.

**The table population.** The parameter table of each cut uses the same dated rule, at 31 December of the cut year. No
part of the universe or of the table uses a listing sign of today.

**What this does.** The rule keeps or drops a company by what was filed by f, never by its later fate. It also changes
the population a lot: most companies that were listed before electronic filing (about 1996), many of them old and large
NYSE and Nasdaq companies, have no 8-A12B on EDGAR, so they are out whether they later died or survived. The blind table
is therefore not a test of those companies; the page says this in these words. This is a limit of scope, not a bias.

**The counts (dates and counts only, no return).** Technology prints for each blind cut the count under the dated rule,
all points and the two upper float thirds, and the four old groups again (listing evidence by f, listed now only, an
8-A12B after f only, a Form 25 or 15-12B after f). It also prints the count of points whose 8-A12B is followed by an
8-A12B/A or a second 8-A12B (a sign of more than one class). Listing dates are decision-side data, so these counts do
not read the blind returns. The floor and the recount rule apply to the new counts.

**The seen years.** The seen persistence calibration (0.064, matched input 0.0612) and the seen share of amendment 4
were measured under the old rule. Both are measured again under the dated rule before the N run, with the reading rules
unchanged: the matched input selects the cell, and if it is above 0.3, a new cell decides. The count of the power cell
is then set by amendment 4 on these new seen shares, and the K-panel run of amendment 2 reads it. If the floor or the
decision fails, item 3 of the decision of the Head of Staff applies; no further remedy.

**The code.** The change of the dated rule comes with a test with fixed answers, written before the run (an 8-A12B
before f; an 8-A12B after f only; a 25 between the 8-A12B and f; a 15-12B after f; a ticker folder with no form; the
example CIK 2034 in the 2012 cut), and a mutant that the test must catch.

**The S rule (amendment 3).** S is computed on the candidates after the dated rule: the candidate list of each blind
cut is the SEC filer list of that date by CIK, and at least 10% of the listed-at-f candidates have no ticker today.

**Disclosure.** Found at the harness code gate (2026-12-03), from dates and counts only, before the K-panel run and the
blind read. The log key of the blind read is the blob of this file after this amendment.

## Amendment 6 (2026-12-03, before any count under amendment 5; data facts of Technology)

**Cause (no count under the rule, no return).** Technology found two facts before the code of amendment 5. (1) A
company that was listed before EDGAR (before about 1996) and never filed a new 8-A12B has no listing form on EDGAR. In a
sample of 3,000 filing lists, 1,202 have an 8-A12B and 1,594 have any of 8-A12B, 25, 25-NSE or 15-12B, so about half
have none. Amendment 5 alone makes such a company "not listed" at every f. That keeps the new listings and drops the
old companies: a selection by listing age, probably larger than the bias that G3 removed. (2) The store has no filing
list for the companies with a ticker folder today; Technology gets them (paced SEC client, one list for each company).

**The dated rule, completed.** Take the forms 8-A12B, 25, 25-NSE and 15-12B of the company filed on or before f.
- If one or more exist, amendment 5 applies: the point is listed only if the latest of them is an 8-A12B.
- If none exists, the point is listed only if the 10-K filed at f has an Exchange Act file number with the prefix 001-
  (a registration under section 12(b)). A file number with the prefix 000- (section 12(g)) or no file number: out.
The file number is the number of the 10-K at f itself, from the entry of that filing in the filing list, so it is
dated at f. It never comes from the company record of today.

**Every candidate has its filing list.** The rule reads the filing list of each candidate, so a missing list must not
decide. Before any count under the rule: (1) each candidate of the blind and the seen cuts, the companies with a ticker
folder today included, has its filing list in the store (a targeted fetch of the missing submissions files of the
candidate CIKs by Technology, under the SEC request limits; not a bulk download); (2) the page prints, for each cut, the
share of candidates with a filing list. The rule runs only when that share is 100%, or when the missing CIKs are listed
with the reason. Without this, the rule would drop the survivors (no list) and keep the companies that left (a list):
a selection by later fate.

**A check of the 001- sign on the seen years.** The sign is measured, not assumed. On the 10-Ks filed 2019 to 2023
(the seen years, where the cover has the XBRL tag dei:SecurityExchangeName), the page prints a table of the branch
(001-, 000-, no number) against the exchange name (present: listed; absent: not listed), with the agreement and the two
error shares. The line, fixed now: if the 001- branch disagrees with the exchange name in more than 10% of its points,
the page reports it as a finding of scope, with the table; the rule stays (decision of the Head of Staff, item 3).
Below the line, the rule stays as written. If the store cannot give the exchange name, Technology says so, and Quality
and Risk decides before any count.

**The count of each branch.** The page prints, for each cut, the points kept by the form branch and by the 001- branch.

**Known errors (all from filings by f, so they do not depend on the later fate).** A company that delisted before
electronic filing can keep a 001- number (in by error). A company listed on Nasdaq before Nasdaq became an exchange
(2006) often keeps its old 000- number (out by error); so the blind table under-counts old Nasdaq companies. The page
prints the count of points that each branch of the rule keeps, and it says in clear words that old Nasdaq companies
with a 000- number are out.

**What follows.** The table population (31 December of the cut year), the counts of amendment 5, the seen calibration,
the seen share of amendment 4 (each measured once, under the final rule of amendments 5 and 6 together), the floor, the recount rule and item 3 apply to the completed rule without change. The
rule is fixed now, before any count under it; the counts do not choose it. The code test of amendment 5 gets two more
cases with fixed answers: no listing form and a 001- number on the 10-K of f (in); no listing form and a 000- number
(out).

**Disclosure.** Found by Technology from the structure of the filing lists, before any count under amendment 5. The
log key of the blind read is the blob of this file after this amendment.

**Decision of the Head of Staff on amendment 6 (2026-12-03, about 11:40 UTC): RUN, with four conditions.**
1. Amendment 6 is the rule (after the PASS of Quality and Risk). It reads only filings by f, and it removes a selection
   by listing age that is larger than the error it adds.
2. The scope limit is large, and the page says it in clear words, not as a detail. Before August 2006 a Nasdaq company
   was registered under section 12(g) and got its 12(b) status with no form, so most Nasdaq companies listed before 2006
   are out in 2012 to 2015 (examples at that time: Microsoft, Intel, Cisco). The sentence for the result, fixed now:
   "The blind test covers companies with a 12(b) listing form on EDGAR and older companies with a 001- file number
   (mostly NYSE and NYSE American), and Nasdaq companies listed after 2006. It does not cover Nasdaq companies listed
   before 2006 that filed no new listing form." Technology prints, counts only, the points that the 000- branch drops,
   for each float third (the float of the decision side). This count describes the scope; it does not change the rule.
3. Amendment 6 is the last amendment of the universe rule. A later finding that is a look-ahead defect (data after f
   changes who is in) is fixed in the code with a gate of Quality and Risk. A later finding that is a limit of scope or
   an error of class dated at f is disclosed on the page and changes nothing. If the floor fails on the new counts,
   item 3 applies as written: no new remedy and no question to the Head of Staff.
4. Cost. The steps left (counts, seen calibration, power-cell n, N run, K-panel run, code gate, blind read) run as one
   sequence with the fewest gates that Quality and Risk judges safe; Quality and Risk decides which gates it can join
   and drops no check. No new study, variant or description beside these steps. If the three sessions (Technology,
   Fundamental Research, Quality and Risk) use more than 250 USD more before the blind read is validated, the Head of
   Staff pauses the work until the weekly reset of 2026-12-09.

## The count of the power cell (amendment 4, item 1; written 2026-12-03 before the N run; holds only after gate G-A)

**Inputs (Technology, PR 444 at dff6933; counts and seen data only; to be validated by Quality and Risk at gate G-A).**
- Two upper float thirds of the blind cuts under the final rule (amendments 5 and 6), 2012 / 2013 / 2014 / 2015:
  634 / 773 / 713 / 694. Each cut is under the floor of 1,282 names.
- The share of amendment 4, seen start years 2017 to 2023: 0.9190 / 0.8834 / 0.8938 / 0.9288 / 0.9190 / 0.9267 /
  0.9326 as printed by Technology; the lowest is 0.8834 (2018).
- The seen rank persistence under the final rule: 0.003; the matched input is 0.000, so the reading rule of item 1 of the
  decision of the Head of Staff reads the cell at 0.05.
- The check of the 001- sign (sample of seen points, 2019 to 2023), the two error shares of amendment 6:
  - the 001- branch (kept): 11% of its points (95% interval 6.3% to 18.6%) name no exchange on their own 10-K at f. This
    is the share that the line of 10% reads, and it is above the line;
  - the 000- or no-number branch (out): 42% of its points (95% interval 32.8% to 51.8%) name an exchange on their own 10-K
    at f, so about 4 in 10 of the points that this branch drops were listed at f.
  By amendment 6 both are findings of scope; the rule stays. The second share is the larger limit: the blind test drops
  many listed companies with a 000- number (probably Nasdaq companies registered before 2006).

**The count.** The smallest blind count changed (from 1,282 to 634), so by the recount rule the base of item 1 of
amendment 4 is the new smallest count: floor(634 x 0.8834) = floor(560.08) = **560 names per cut, 4 cuts**. The N run
and the K-panel run of amendment 2 use 560 x 4, variant b, the input of rank persistence of the 0.05 cell.

**What applies.** The floor fails. By the decision of the Head of Staff on amendment 6 (item 3), item 3 of the decision
of 03:09 UTC applies as written, with no new remedy: the 90% stays, the test runs, and a fail is stated at the strength
s90 that has 90% power in the mean curve of the K-panel run, with the fixed fail sentence. The page also prints "under
the size floor" as a fact of size. The grid of strengths (fixed now, before the K-panel run):
1. If the grid does not reach 90% mean power, it is extended in steps of 0.01. Each added strength is one more grid
   point of the same run: the same 10 panels (seeds 1 to 10), the same N, the same simulation seeds and the same cell.
2. s90 is the linear interpolation between the last grid strength under 90% and the first one at or above 90% (the first
   crossing, scanning up). This gives a slightly larger s90 than the curve itself, so it is conservative.
3. The page prints the whole mean curve and says if it is not monotone.
4. A cap: if no strength up to 0.20 reaches 90%, the page says "s90 is above 0.20", and a fail uses this sentence (the
   fixed sentence of item 3 would be false, because the power at 0.20 is under 90%): "V1 failed. s90 is above 0.20: even
   with a top-fifth edge of 26.9 x 0.20 = 5.4% a year (a sleeve advantage of about 6.6 to 7.0 points a year after cost
   and drag), the test would have passed in fewer than 9 of 10 cases. So this fail does not show that an edge of that
   size is unlikely; it shows only that the test is too small to find one." Technology gives the cost estimate of the
   extension before the run (the cost stop of 250 USD). (Corrected 2026-12-03, before any K-panel result: Quality and
   Risk corrected its own condition, which used 0.20 "at least" in the sentence of item 3.)
5. s90 is printed to 3 decimals. The fail sentence uses fixed formulas from the target table of section 1, and the
   example numbers of item 3 (0.082, 2.2%, 1.8 points) are replaced by the computed values:
   - the top-fifth edge E = 26.9 x s90 (percent a year), printed to 1 decimal;
   - the sleeve advantage after cost and drag, as a range: from 1.54 x E - 0.3 - 1.37 to 1.59 x E - 0.2 - 1.37 (points
     a year; the ratio top 20 / top fifth 1.54 to 1.59, the cost 0.3 to 0.2, the drag 1.37), each printed to 1 decimal.
     The sentence says "a sleeve advantage of about A_low to A_high points a year after cost and drag". At s90 = 0.082
     this gives E = 2.2 and 1.7 to 1.9 points (the example of item 3 used one value, 1.8).

**The N of amendment 2.** N is measured on synthetic panels of 560 x 4 (not 1,282 x 4), by the same recount rule.

**One rule for a table under the floor.** Section 3, item 3, says that a table under the floor prints "it does not
decide" and no V1 verdict. For this case, the decision of the Head of Staff on amendment 6 (item 3 of the decision of
03:09 UTC) governs: the page prints the V1 verdict, "under the size floor" as a fact of size, the power sentence of
amendment 4 ("The power was computed for n = 560; the read has n = Y."), and, on a fail, the fixed fail sentence at s90.
The code today prints "under the size floor; it does not decide" for the V1 and TOTAL lines; Technology changes it, with
a test with fixed answers, before the code freeze (gate G-C). No read is made before this change.

**The window of the 001- check.** The spec named the 10-Ks filed 2019 to 2023. Technology used the 10-Ks with f on or
after 2021-07-01, because the cover tag dei:SecurityExchangeName was phased in (small filers tag the cover from periods
ending on or after 15 June 2021). This change was made by Technology, with that reason; it was not in the spec. The page
says so.

No other change.

**Change of the decision of the Head of Staff (2026-12-03, about 14:20 UTC).** The blind data can be read one time only,
so no blind read is made before the word of the Head of Staff. The gates, the counts and the power cell go on inside the
cost cap. After the G-A verdict and the K-panel run, the Head of Staff gets: the count of the two upper float thirds for
each blind cut, the count of the power cell, the power at 0.075 and s90 of that cell, and the size of two scope errors
(the points that the 000- branch drops, and the points dropped because the latest listing form by f is a Form 25 or
25-NSE while the company still files the 10-K of f with a 001- number, a sign of a delisting of one class only). The
Head of Staff then decides between (a) the read with item 3 as written and (b) one more dated rule for that delisted
branch before the read. For this one case, this replaces condition 3 of the decision on amendment 6 ("the last
amendment"). Option (b) is not prepared before that decision.

**Conditions of Quality and Risk on this change (gate G-A, 2026-12-03).** (1) If the Head of Staff chooses (b), the
design says that the rule was chosen after the scope counts were seen. (2) Under (b), the counts, the count of the power
cell, the N run and the K-panel run are done again and gated again, inside the cost cap.

## Amendment 7 (decision of the Head of Staff, 2026-12-03 about 16:45 UTC; before the blind read)

**When and on what.** Made after the scope counts and the synthetic power of the 560 x 4 cell were seen (gates G-A and
G-B). No return and no outcome was seen. This is option (b) of the change of 14:20 UTC.

**Reason.** At 75.6% power at 0.075, a fail says only that an edge of 2.6% a year is unlikely (s90 0.097), which does
not answer the question of the target (1.5 points a year for the sleeve). The blind data is read one time, so the test
must be able to answer it.

1. **The rule (the delisted branch only).** When the latest of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or
   before f is a 25, 25-NSE or 15-12B, the point is listed if the 10-K filed at f has a 001- file number; if not, it is
   out. All else of amendments 5 and 6 stays. The 000- branch does not change (a fix needs the cover text of each 10-K;
   it stays a stated limit of scope). The same-day case stays as it is.
2. **The check, fixed before its number (decision side only, seen years).** With the tool of the exchange sample (f on
   or after 2021-07-01; the seed fixed before the draw), take 100 points of the group "the latest form by f is a 25,
   25-NSE or 15-12B, and the 10-K of f has a 001- number". If 80 or more of the 100 name an exchange on their own 10-K,
   rule 1 is adopted. If fewer than 80, rule 1 is not adopted, and option (a) applies as written (n 560, s90 0.097). No
   third option, and no question to the Head of Staff.
3. **With rule 1 adopted.** The counts, the count of the power cell, the N run and the K-panel run are made again and
   gated again (the two conditions of Quality and Risk on the change of 14:20 UTC). The floor rule and item 3 apply to the
   new numbers as written. The scope sentence of the result also names the remaining limits: the old Nasdaq companies
   with a 000- number, and the companies that the 001- rule keeps by error after a real delisting.
4. **The word for the blind read (given now).** The read is made one time, and logged, when Quality and Risk has passed
   the new counts and power (or option (a) by item 2) and the code gate G-C. After (b), the read runs whatever the power;
   item 3 gives the sentence. Amendment 7 is the last change of the universe rule; a later finding of scope is disclosed
   only. The validated read goes to the Head of Staff first, before any other reader.
5. **Cost.** The cap of 250 USD stays (about 42 USD used since 11:35 UTC).

**The check, in detail (conditions of the gate of Quality and Risk, written before the draw).**
- The seed is 17. The draw is 100 points without replacement from the group of item 2, in the seen list
  v6_cut_ciks_seen_2026-12-03.csv. If the group has fewer than 100 points, all are taken, and the line is 80% of them.
- "Names an exchange" means the common equity, not any security. The 10-K at f names an exchange in
  dei:SecurityExchangeName for a class whose dei:Security12bTitle names common stock, ordinary shares or a class of shares
  (Class A and similar). Classes named as notes, debentures, preferred shares, depositary shares of preferred shares,
  warrants, rights or units do not count. If the tag is missing, the point counts as "not named". The page prints the
  title text of each point, so that Quality and Risk can check each decision.
- **The exact test of a title (written before the draw, for the code; the first security word decides).** Each
  dei:Security12bTitle is paired with the dei:SecurityExchangeName of the same contextRef.
  1. Normalise the title: lower case, HTML entities decoded, a non-breaking space as a space, one space between words.
  2. Find the first of these words in the title, each matched only as a whole word or its plural (unit or units, note or
     notes, right or rights, warrant or warrants, bond or bonds, debenture or debentures, share or shares; "ordinary
     share" and "capital stock" as whole-word phrases): the equity words "common",
     "ordinary share", "capital stock", "beneficial interest", "shares", "stock"; the other words "note", "debenture",
     "bond", "preferred", "preference", "warrant", "right", "unit", "depositary".
  3. If the first word is an equity word, the title counts, except when the title contains "common stock purchase" or
     "ordinary share purchase" (a warrant or a right).
  4. If the first word is "depositary", the title counts only if it contains "ordinary share" or "common" and does not
     contain "preferred" or "preference".
  5. Any other first word, or none of the words ("none", "n/a"), does not count.
  6. The point names an exchange if at least one pair has a title that counts and a non-empty exchange name. An exchange
     name with no title in its context, and a title with no exchange name, do not count.
  Fixed-answer tests. Count: "$1.00 par value common stock"; "common, $1.00 par value"; "class a common"; "evergy, inc.
  common stock"; "american depositary shares, each representing two ordinary shares"; "common stock and associated
  preferred stock purchase rights"; "community bancorp common stock"; "united rentals, inc. common stock" (the whole-word match). Do not count: "common stock purchase warrants"; "warrants to purchase common stock";
  "units, each consisting of one share of class a common stock and one-half of one warrant"; "depositary shares, each
  representing 1/1000th of a share of 6.0% series a preferred stock"; "5.25% senior notes due 2030"; "none".
  A known limit: a company name that is itself one of the other words (for example "preferred bank common stock") is
  decided wrongly. The coded rule decides the count. Quality and Risk reviews the printed title of each of the 100
  points, and each decision that differs from a reading by a person is disclosed with the count; it does not change the
  result.
  Before the draw, Quality and Risk runs the final rule on the 200 covers already in the store (the check of amendment 6),
  and each title must be decided as a person would decide it. The page prints each title, its pair and the decision.
  The seed stays 17 (population 1,871 seen points).
- The page states the decision with the Wilson 95% interval of the share, and this sentence: "The check is on filers of
  2021 to 2023; the rule applies to the cuts 2012 to 2015."
- The fetch is about 100 paced 10-K requests by Technology, into the store, pushed before Quality and Risk reproduces
  the check.
- With rule 1 adopted, item 3 also covers the seen calibration: the rank persistence (and its cell) and the usable share
  of amendment 4 are measured again under rule 1 before the new count of the power cell, because the population changes.
  The order is: the counts, the seen calibration and the share, the count of the power cell, the N run and the K-panel
  run, each gated again.


**Log key.** The key of the blind read is the blob of this file after this amendment.

## The count of the power cell under amendment 7 (written 2026-12-03 before the new N run; inputs validated by Quality and Risk)

**The check of amendment 7, item 2.** 89 of 100 sampled points (seed 17, 100 of 1,871) name an exchange for the common
equity on their own 10-K at f (Wilson 95% interval 81.4% to 93.7%; without the 2 fund points, 87 of 98). The line is 80,
so rule 1 is adopted. Reproduced by Quality and Risk.

**Inputs under rule 1 (counts and seen data only; reproduced by Quality and Risk with fa and an independent script).**
- Two upper float thirds of the blind cuts 2012 / 2013 / 2014 / 2015: 878 / 1,038 / 957 / 946. Each cut is under the
  floor of 1,282, so item 3 applies as written.
- The lowest usable share of amendment 4 over the seen start years: 0.9000 (2018).
- The seen rank persistence: -0.005, so the reading rule reads the cell at 0.05 (the match at 790 names is run before the
  N run).

**The count.** floor(878 x 0.9000) = floor(790.2) = **790 names per cut, 4 cuts**. The N run and the K-panel run of
amendment 2 use 790 x 4, variant b, the cell at 0.05, with the grid rule of the power-cell section above (first
crossing, cap 0.20). This replaces the count of 560 for the read. The scope sentence of the result names the remaining
limits (amendment 7, item 3).
