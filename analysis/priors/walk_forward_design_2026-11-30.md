# Walk-Forward Test of the Automatic Model: Design (M2)

*One command that calibrates the automatic model to each year Y on every listed company of that date, scores the years
after Y, and writes one page. Chain row M2; needs M1 (the universe of each date with the companies that left, and total
returns) and B2 (the signal panel). Nothing is built or run before the gate of Quality and Risk. Owner words of
2026-11-30 (relayed by the Head of Staff): "we need an efficient low token cost way to do so/calibrate and test ... We
need more than only 20 years of data"; "You should think of ways to improve the company test, not just accept"; "I want
for all stocks, that did poorly and well. We don't want survivor bias in our model."*

## 1. Why the test of record is not enough

The run of record (`analysis/priors/auto_returns_2026-11-30.txt`, `docs/models/pit-and-returns-tests.md`) has five
faults that this design removes: the table was estimated on all years (also the years after T); the date of each
observation is a fixed 100 days after the fiscal year end, and the values are the restated ones; the 3-year windows
overlap, so its t of 2.4 over 7 years is too high; the universe is the companies of today (survivors); and it does not
ask if a simple ratio gives the same signal for less.

## 2. The command (one command, one page; the detail goes to files)

`fa dcf walkforward --cuts Y1..Y2 --cache DIR --out PAGE`. No agent; no network. The scheduled run (Technology) calls
it once a month. For each cut year Y:

1. **Universe of the date (M1).** Every company with a listed stock and SEC filings on that date, with the companies
   that later failed or were bought, and their total return to the last price. Groups: an index member on that date;
   other; the companies that left (by reason).
2. **Calibrate on that universe only (section 6: no fit to the price).** The parameter table from the facts filed on or
   before the end of Y, of all companies of the universe of that date, failed ones included (HIDDEN-ASSUMPTIONS #181:
   a table of survivors puts the growth too high). No price, return or value / price enters the table.
3. **True point in time; facts as first reported.** The date of an observation is the filing date (`filed`) of the
   10-K of the base year; the values are those of that day (the vintages of B2: the first-reported value; a later
   restatement does not enter). The cut of the table is by filing date: a fiscal year enters the table of cut Y only if
   its 10-K was filed on or before the last day of Y; a fiscal year filed after that day is not read (its facts are not
   in the vintage of the date). The price is the close of the first trading day after the filing. A poison run (each
   value filed after the date multiplied by a factor) must give the same rows.
4. **Score the bands** (the `fa dcf pit` rows, row of record and the V2 diagnostic; the utilities in their own rows).
5. **Score the value.** The rank of P50 / price against the total return at 1 and 3 years; quintiles; the top quintile
   against the equal weight of all scored names of the same date.
6. **The rivals (defined now).** On the same names, dates and closes: free cash flow to price, earnings to price, book
   value to price. Free cash flow = operating cash flow less capital spending of the last fiscal year; earnings = net
   income to common of the last fiscal year; book value = common equity at its end; all from the first-reported facts
   of the vintage. At the 10-K filing date the last fiscal year is the trailing 12 months. Each is divided by the market
   value (the close times the shares of the vintage).
7. **Exits (the primary rule, changed before the first run; head check of Quality and Risk).** A company that leaves:
   the total return to its last price (M1), plus a last return by the reason of the exit (from the SEC archive: Form 25,
   Form 15, 8-K item 2.01). A merger or a purchase: the last price (the literature gives about +2%). A performance exit
   (a delisting for failure, a bankruptcy): the last price, then -30% (the literature standard: Shumway 1997; Boualam,
   Gomes and Ward 2012; `analysis/macro/2026-11-30-delisting-returns.md`, M5). An exit with an unknown reason, and a
   voluntary exit (CRSP-type codes 570 to 573): the last price. Report rows for V1, V2 and V3: performance exits at -42%
   (severe; 2000-2011) and at -100% (the worst bound), and all exits at the last price only (the old rule). The reason
   for the change: the last price alone biases the return of a performance exit up.

## 3. The page

First lines, in this order: the store and code commits; the survivorship state; the years of data; for each base year
the count of companies in the universe, with a model, with a price, that left (by reason); **the share of the universe
that the model can value, by class** (standard, bank, insurer, utility, real estate, miner, fund, other), with the count
of companies that it cannot value; the run time and the token cost; the count of variants of the family. Then the pass
table (section 4), then the parts of section 5.

## 4. Pass and fail (written before the first run; the commit of this file is the pre-registration)

The page prints the commit of this design file. A change of a pass rule after it is a new design gate. Inside a run no
rule is tuned for a cut, a size or a sector: only the table of step 2 is estimated. A monthly run with no change of code,
data or option is not a new variant; a run with a changed option is.

The years 2017 to 2026 were seen when the defaults were chosen: each cut whose scored years are before the date of this
design is labelled "not blind". A PASS is "consistent with" an edge; it is not a proof.

| Part | Pass | Fail |
|---|---|---|
| S. Survivorship | Every cut uses the M1 universe with the companies that left | Any cut on the names of today: the page prints SURVIVOR BIAS and no part can pass |
| P. Point in time | The poison run gives the same rows | Any row moves |
| H. Placebo (the check of the harness) | Version 5: 500 placebo runs, P50 / price shuffled inside each cut (seeds 1 to 500); the mean of the placebo rank correlation over the 500 seeds is inside 2 standard errors of 0 (the harness is centred). The run of seed 7 stays on the page as a report row | The mean is outside 2 standard errors: the harness is wrong and the total is FAIL whatever V1 says; the page stops after H |
| B. Bands | The T1 band rule (inside 75% to 85%, each tail 5% to 15%) in at least 80% of the cells (cut x series x horizon, row of record) | Below 80%; each failing cell is listed |
| V1. Rank, honest error bars | The mean rank correlation of P50 / price with the 3-year excess return (version 4) is above 0, AND its Newey-West t AND its two-way cluster t are each above the 95th percentile of the same t over the 500 placebo runs of H (version 5: the critical value comes from the placebo, not 2.0), AND the mean is above the 95th percentile of the placebo means | Any of the three fails |
| V2. Spread | The top quintile beats the equal weight in at least 60% of the cuts at 1 year, AND the mean excess of the top quintile over the equal weight over the cuts is above 0 with a Newey-West t above the 95th percentile of the same t over the 500 placebo runs (version 5) | Either fails |
| V3. Rivals | On the same names and dates, the rank correlation of P50 / price beats EACH rival (step 6) in the mean over the cuts, with a t of the paired differences (cut by cut) above the 95th percentile of the same t over the 500 placebo runs (version 5; in a placebo run P50 / price is shuffled and the rivals are not) | Any rival not beaten: the page says "the engine does not beat a simple ratio" |

**Version 4 (2026-11-30, after run 1; the design gate of Quality and Risk).** The return of the tests H, V1, V2 and V3 is
the EXCESS return: the total return of the company less the equal-weight total return of all scored names of the same cut
over the SAME window (from the entry close of that company to its end close). The rank correlation of V1 is computed
inside each cut on these excess returns. The shuffle of H and of V1 permutes P50 / price inside each cut. The raw total
return is a report row. Reason: run 1 (PR 382; sp500, cuts 2017 to 2023) shuffled inside each filing date, as version 3
said; a filing date holds 1 to 3 companies, so the shuffle kept the timing of the filings, and H failed (placebo t 2.59,
near the real V1). The change is to the null (the shuffle group) and to the return measure of the score (the excess over
the equal weight of the same cut and window). Both changed after run 1. No threshold changed. H can no longer pass or fail
by the timing.

The design gate of Quality and Risk accepted version 4 with 5 conditions (2026-11-30). The change of the return measure
also changes the score, after a seen result, so:
1. Run 1 stays the record: TOTAL FAIL (S, H, B, V1, V2 FAIL; P, V3 PASS). The version 4 page prints the run-1 rows beside
   the version 4 rows, and its first lines say that H, the shuffle group and the return measure changed after run 1, and
   why.
2. The seen cuts (2017 to 2023) under version 4 are "design changed after a seen result; not blind" and cannot make a
   PASS of record on their own. The decisive test is the blind table: the cuts before 2014 (M3) and the years after the
   date of this design, read one time under version 4, with no further change before that read.
3. H first: if the version 4 placebo gives a t of 2.0 or more in size, the page stops after H (no V row is read as a
   result), and the harness is corrected before any V reading.
4. No other change: the thresholds, the three conditions of V1, V2, V3, B, P and S stay as in the commits 84230a2,
   8922be3 and 26290cc. The raw total-return rows stay on the page as report rows.
5. The variant count goes up by one (version 4), and the deflated measures use it.
The page prints the commit of this version.

**Version 5 (2026-12-01, after the version 4 run stopped at H; no V row was read).** The measurement of Technology
(PR 382, report only, 500 placebo seeds, cuts 2017 to 2023, S&P 500 list, store 7b43b81e): the placebo is centred (the
mean rank correlation has a median of +0.001 and a standard deviation of 0.022 over the seeds); seed 7 (-0.041) is in the
tail, about 1.9 standard deviations out. With 6 cuts, a t of 2.0 is not a 5% line: the share of correct placebo runs
with |t| of 2.0 or more is 27.6% for the Newey-West t with 3 lags, 15.4% with no lag and 10.6% for a plain t; the
one-sided false pass of the t part of V1 is 13.4% (Newey-West, 3 lags) against 2.5% for a correct test. So: (a) H tests
the centre of the placebo distribution (500 seeds), not one draw; (b) each t condition of V1, V2 and V3 uses as its
critical value the 95th percentile of the same t over the 500 placebo runs (a one-sided 5% test by construction), in place
of 2.0; (c) the condition of V1 on the shuffle percentile stays (now from the same 500 runs). Only the critical values
and the H rule change: the statistics, the excess return, the 60% of V2, B, P and S do not. The page prints the critical
value of each t beside the t. The conditions of version 4 stay: run 1 and the version 4 run stay in the record; the seen
cuts are "design changed after a seen result; not blind"; the blind table decides; the variant count goes up by one.

The design gate of Quality and Risk accepted version 5 with 8 conditions (2026-12-01):
1. Evidence: the 500-seed table (one row a seed: the mean rank correlation, the Newey-West t with 3 lags and with no lag,
   the plain t, the cluster t, the t's of V2 and V3), with its command, store commit and code commit, is committed in
   analysis/priors/walkforward_placebo_seeds_2026-12-01.csv and .md (Technology, branch claude/m2-walkforward, PR 382;
   commit 6281090; command `fa dcf walkforward --cuts 2017..2023 ... --placebo-seeds 500 --placebo-csv`, store 7b43b81e,
   code 08aaf7d with the change of 6281090; it holds no value of the real score); this paragraph cites it. The same file
   gives the share of |t| of 2.0 or more under the placebo for the two-way cluster t (12.8%) and the Newey-West t of V2
   (17.8%).
2. The version 4 run stays in the record as "stopped at H (seed 7, Newey-West t -2.76)".
   The version 4 run computed V1 to V3 in memory only: its page printed "not read: H failed first" for V1, V2 and V3, and
   no version 4 V value was written to a file or to the text of PR 382 (Technology, 2026-12-01). The only V numbers in
   that text are the run-1 rows (raw returns, the shuffle inside each filing date). The report of the 500 seeds holds
   placebo statistics only.
3. Persistence. The placebo of the cut shuffles each cut alone, so its rank correlations are independent from cut to cut.
   The real ones are not: P50 / price persists from year to year, and the 3-year windows of adjacent cuts overlap; with 6
   points a Newey-West t cannot measure this. So a second placebo keeps the score path of each company: one permutation
   of the company identities for all cuts (a name with no partner in a cut drops out of that cut). Each t condition uses
   the LARGER of the two 95th percentiles, and the page prints both.
4. The null of V3 is paired: in each placebo run, the P50 / price score and the rival score of each company are swapped
   with probability 1/2 inside each cut, and the critical value is the 95th percentile of the paired t (under both
   placebos, the larger). A shuffle of P50 / price alone would centre the paired t below 0 and make V3 too easy.
5. H: the standard error is the standard deviation of the 500 seed means divided by the square root of 500. A uniform
   permutation has an expected rank correlation of exactly 0, so H checks the shuffle code; a correct harness fails H in
   about 5% of runs. The page prints the 5th, 50th and 95th percentile of each placebo statistic.
6. The blind table (the cuts before 2014 and the later years) gets its own 500 placebo runs on its own cuts (seeds 1 to
   500, fixed now); no critical value is carried over from the seen cuts.
7. The first lines say "third change after a seen result (version 5)"; the variant count goes up by one. Version 5 is the
   last change before the blind read: a later change to H or to a critical value makes the seen-cut table "not of record".
8. A code gate before the run of record, with fixture tests: a planted score with a known positive rank correlation passes
   V1; a random score passes V1 in 1% to 9% of 1,000 seeds (amended by Quality and Risk, 2026-12-01: V1 is the AND of three
   conditions, each against the larger of two critical values, so its joint false-pass rate is below 5% by construction;
   the first build measured 1.9%); a random score passes EACH t condition alone in 2% to 8% of 1,000 seeds; a score equal
   to the rival fails V3.
The excess of version 4 (over the equal weight of all scored names of the same cut, over the same window) is date-matched
already (the cause of the placebo drag of the panel, T-20261201-matched-benchmark).

**The shuffle group (version 4 against version 5).** Version 4 and version 5 permute P50 / price inside each cut over the
points that enter the statistic: for H and V1 at 3 years, the points with a 3-year return; for V2 at 1 year, the points
with a 1-year return; for V3, the same points as V1. The group does not change from version 4. The first build of the
version 5 harness (PR 382, bc3d7b5) permuted over all points of the cut; it is corrected to this group before the code
gate. For that reason the seed-7 row of the first build (-0.024, Newey-West t -2.24) differs from the version 4 value
(-0.041, Newey-West t -2.76); with the group corrected, the seed-7 row must equal the version 4 value again, and the code
gate checks it.

**Frozen (Quality and Risk, 2026-12-01; chiefs/louellet-git/quality/RECORD.md, 6afed2f).** A test run of that first build
on the real store reported its total line "FAIL on S, B and the V rows" (no V number); Technology disclosed it. So the
design is frozen from now: any change to H, a critical value, the null or a statistic before the blind read makes the
seen-cut table "not of record". The run of record prints this disclosure in its first lines, with "H passed in the test run: +0.0003, standard error 0.0010".

The total is PASS only if S, P, H, B, V1, V2 and V3 pass. Reported on the page with no pass rule: V1, V2 and V3 with and
without the years 2020 to 2022 (a reader must see whether one regime carries the result); the exit rows (step
7); the groups (index members, other, leavers; size; sector).

**The blind table.** The defaults were chosen on 2017 to 2026, so the cuts before 2014 that M3 brings were never seen.
The first run with M3 data reads those cuts ONE time, as a separate blind table with the same pass words, and no rule
of the model or of this page changes before that read. Years scored after the date of this design are blind too, and
get the same table when they arrive.

## 5. Reports with no pass rule (phase 2, after phase 1 shows the work is worth it)

- **The calibration change:** the table on the full universe against the table on survivors, for each cut: the growth
  level and the fade.
- **Failure:** for each class, the share of companies that failed or were bought below their price in the years after
  T, and whether the P10 to P90 range of the value held their outcome (the last price; 0 for a failure with no
  recovery).
- **The middle:** the median error of the P50 of revenue and of free cash flow against a naive forecast (the last
  value) at T+1 to T+3; where the real values fell in the whole range, in tenths.
- **Who moves to whom:** for P50 / price far from 1, does the price move toward the value, or the value toward the price,
  over 3 years.
- **Ranks inside the sector and inside the size group** (V1 neutral to sector and to size), beside the plain ranks.
- **Companies with no model:** for each base year, the count refused, with the reason.
- **Factor exposure of the top quintile (added 2026-11-30 through the design gate, before any run):** the monthly return
  of the top quintile of P50 / price less the equal weight of the scored names, regressed on the French factors
  (market, size, value, profitability, investment, momentum), with Newey-West errors. The page gives the loadings, the
  intercept (the part that the plain classes do not explain) with its t, and the share of the variance that the factors
  explain. Reason: the class "cheap on cash flow against the price" earned +3.0% a year from 1951 to 2026 in large
  companies but -6.8% a year in 2017 to 2025 (`analysis/macro/2026-11-30-value-history.md`); if the signal is that
  class with a new name, the sleeve is a bet on its recovery. The French files are used under the decision of Quality
  and Risk (a private store copy; the page shows only public aggregates, with the citation). Conditions of the gate:
  (1) the page prints only the loadings, the intercept with its t (Newey-West, 12 lags), the share of variance explained
  and the month count, never a monthly series of our quintile or of the factors; (2) the intercept is not a pass rule
  and not a claim of an excess return: the row says what the signal is exposed to (a risk fact for the sleeve), and it
  is never a reason to change the engine without a model-change gate; (3) the months are aligned: our daily returns are
  compounded to calendar months, and only the months that both sides have are used (the French files end at their
  build month). A report, no pass rule.
- **The part of P50 / price that the rivals do not explain:** its rank correlation, as a report beside V3.
- **The ladder (a FIXED list of 4 variants, named now, each counted as a variant; never a search):** L1 the free cash
  flow yield of the model's first year (no growth, no fade); L2 L1 plus the growth fade of the model; L3 L2 plus the
  company discount rate (beta and the fixed-point weight); L4 the full model (P50 of the paths). The page gives V1 and
  V3 for each. These 4 steps are the only variants of the ladder, each counts in the variant count, and the ladder is
  never used to choose a model part for the engine without a model-change gate.
- **One observation at each filing:** needs the trailing four quarters as an input of the model (a model change and its
  gate; a ticket to open after phase 1); until then, one observation a year at the 10-K.

## 6. Order of the work

Phase 1 (decides if the rest is worth the work): S, P, H, the walk-forward table on the full universe, V1 with its error
bars, V2, V3 with the rivals, the exit rows. Phase 2: section 5. Technology gives M1 (universe and leavers; the last
price needs a source of delisted prices), the rival ratios and the shuffle as panel columns after B2.

## 7. Cost

One process; the models of each cut are kept by (store commit, code commit, cut), so a second run with no change reads
the cache. The placebo shuffles the panel (about 2 s a run, Technology), so 1,000 runs are a few minutes. No agent in a
run; one page.

## 8. What stays open

- The last price of the companies that left needs a source (M1). Until it exists the page prints SURVIVOR BIAS.
- The years before 2009 come from the free SEC archive (M3). Until then the first cut is 2014 (6 fiscal years from
  2009).
- The classes with no model (banks, insurers, real estate, funds, others): the first lines give their share; the chain
  rows V1, V3 and the bank form close it.

Status: version 5 (the critical values from 500 placebo runs and H on the centre of the placebo, after the version 4 run). Before it, version 4 (the excess return and the shuffle inside each cut, after run 1). Author: the Head of Fundamental
Research, 2026-11-30. Version 3: the 13
points of the Head of Staff and the 8 changes of the read of Quality and Risk (PASS WITH 8 CHANGES, on version 1). After
it: a code gate, and a read of the first page with M1 data before anyone quotes it.
