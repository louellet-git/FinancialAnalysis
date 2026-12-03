Status: VALIDATED by Quality and Risk (G-D, 2026-12-03, on commit 6678a20, with the header conditions A to D below). The one logged blind read of record of design version 6 (amendment 7, option b). The page goes to the Head of Staff first.

- Run: 2026-12-03, ended 21:37:54 UTC, 18 min 28 s wall, 70 min CPU on 4 cores, exit 0.
- Binary: release build of code commit ec21af502508ca29aac6547f332fe04b380a8351, sha256 e6d9d8b95c7f71be4eac1c96787d28d416efda56df72aa35be43847dca4de700. The log format of the frozen code has no binary field, so the hash is in the pre-read record, written at 2026-12-03 21:19:27 UTC before the start: `analysis/priors/v6_blind_read_prerecord_2026-12-03.txt` (scratch paths replaced by `<scratch>`, `<worktree>`, `<store>`).
- Design file blob (log key): 40a5800a6c82dfef7d6e80f4a2b543a223e367e3. Store: fa-data 5aa2dd984fdcde914bafdf03295de154d28ab87c (private, clean).
- Log line: `analysis/priors/blind_read_log.tsv` (written by the run before any store read).
- Panel: built new from the store in this run (the v6 path keeps no cached panel); condition of the Head of Staff on runs of record.
- Command: `FA_REPO=<worktree> fa dcf walkforward --version6 --blind-read-of-record --placebo-runs 5000 --cache <store> --cuts-file analysis/priors/v6_cut_ciks_2026-12-02.csv --out <scratch>/blind_read.md`

Notes of Quality and Risk (G-D, conditions A to C). They change nothing of record; the verdict of record is the page below.

- A. The control row (design item 8) is empty: 0 selected survivors with closes at both ends. Cause: the price file `prices.json` of a survivor in the store starts in 2016 for most survivors (a 10-year window; QA sample: 814 of 1,029 files start in 2016). So no survivor has a close at t1 in 2012 to 2015. This is a data limit, not a code defect, and the freeze did not catch it. The control row is computed only inside the logged read, so it is not run again. (`prices_yahoo.json` goes back further, but the frozen code reads `prices.json`.)
- B. The V2 mean excess (-64.3% low, -64.1% high) is not read as a size. A top-fifth mean cannot go below -100%, so a mean cut excess near -100% needs a very large equal-weight mean. A possible cause is a few extreme proxy returns: the scale filter checks t0 only, not t1 or t2. This is not checked; a check needs the blind returns, and it can run only as a description after the read, and only if the Head of Staff decides so. V1 uses ranks inside a cut, so one outlier moves only its own rank, and the V1 verdict stays.
- C. The fixed text of the page says "Cut 2011 has too few names (463 in the two upper thirds)". The table of this run shows 370. The frozen text is old (it is from before amendment 7); the code is not changed.
- The critical values of the Newey-West t (4.6 to 5.0) come from the design (4 cuts, 3 lags); the power run at 790 x 4 used the same placebo.

The text below is the page of the run, unchanged.

---

# Version 6 float table: the blind read of record
DESIGN VERSION 6: the fourth change after a seen result (versions 3, 4 and 5 came before it). The trigger was the power study, which followed the seen FAIL. The count of variants of the family is 4 (design version 3 run 1, version 4, version 5, and this version 6; the count goes up by one). Version 6 governs only the blind table; the seen table (2017 to 2023) keeps its version 5 verdicts of record and is never judged again under version 6.
The table: the float table of the free price route (design 3b). The price is a proxy: the public float of the 10-K cover divided by the cover share count; it is public only in the 10-K filed after its float date, so the signal at the decision date f uses the last proxy that is public at f (the float date t0 printed in that 10-K), and the return starts at the next float date t1, after f. Every return is a proxy return. The close is the control row only.
The selection (3b item 6, step 2): V1 decides on the points of the two upper float thirds of each cut (the float printed in the 10-K filed by f), with plain ranks, and the placebo shuffles inside the same points. V1 of all points and V1 of the lower third are printed as descriptions only. The blind table and its claim cover only the two upper float thirds of each cut.
The blind table (amendment 1): the start years 2012 to 2015, 4 cuts. Cut 2011 has too few names (463 in the two upper thirds) and is printed as a description with the words "under the size floor". The B row of cut 2011 was seen on 2026-12-02 (disclosure of the design): it is marked "seen 2026-12-02", and B of a table that holds it is not blind.
What a V1 PASS means: the signal has information about later returns (an equal-weight-excess rank correlation); it does not show that the model adds over a simple ratio (V3; power about 52% against the free cash flow yield at the target) and it is not a proof of a money edge (the cost and the tracking risk). A V1 pass shows information, not size.
Disclosure 1 (design 3b item 6). The step rule (commit 993f079, 21:42 UTC) was written after the plain level number and after the float-size pattern of `fa dcf float-proxy check` (code 2bb24a7, run at 21:30 UTC) were seen. The threshold 0.95 was earlier (commit afafcc4). So the choice of the two upper float thirds is a data-quality choice made after a look at data-quality numbers. No return and no blind cut was seen, so it cannot bias the blind V1; but it is not a pre-registered choice.
Disclosure 2 (design 3b item 6). Step 2 passes by 0.007, with a sampling error of 0.005 to 0.007 (bootstrap: P(mean >= 0.95) 85% to 93%; the years 2018 and 2022 are below 0.95), on survivors, on seen cuts, with the proxy validated for 2017 to 2023 only. The plain mean 0.94926 is 0.0007 below 0.95 (about 0.2 standard errors); the data cannot tell it from 0.95, but the rule is a hard line.
Rule (c) refuses companies, as a share of the candidates of the cut (counted, by start year): 2011: 16.5 % refused by rule (c) (equity-weight refusals alone: 3.2 %); 2012: 15.3 % refused by rule (c) (equity-weight refusals alone: 2.9 %); 2013: 12.2 % refused by rule (c) (equity-weight refusals alone: 4.3 %); 2014: 15.7 % refused by rule (c) (equity-weight refusals alone: 7.5 %); 2015: 18.6 % refused by rule (c) (equity-weight refusals alone: 9.5 %). The share depends on the table of the cut; the claim covers only the companies the model values.
The floor is 1282 names in the two upper float thirds of EACH of the 4 blind cuts (start years 2012 to 2015). The rule text of amendment 1 says 1,288; the counted minimum after the fixes of Quality and Risk was 1,283, and 1,282 after the F7 fix (amendment 2). A cut under the floor is a fact of size: the page prints it, and the verdict lines are read as for a table at the floor (decision of the Head of Staff on amendment 6, item 3).
The single-panel power cells at 1,283 and 1,282 names are noise and are not read; the power of record is the mean over 10 panels (amendment 2).
The check "the 2012 table": the cut of the points of start year 2012 (year of f minus 1) is cut 2009: 4 points, cut 2010: 450 points, cut 2011: 5624 points, cut 2012: 11 points, cut 2013: 8 points, cut 2014: 2 points. The 2012 table is the table of cut 2011. The check runs for the start years 2013 to 2015 only.
Candidate list: `analysis/priors/v6_cut_ciks_2026-12-02.csv`, 28348 rows, 27633 points after the first-f rule, 9030 CIKs, 1309 survivors in the store.
Store commit: 5aa2dd984fdcde914bafdf03295de154d28ab87c. Code commit: ec21af502508ca29aac6547f332fe04b380a8351.
Run time to the counts: 200 s.
Design file: `analysis/priors/walk_forward_design_v6_2026-12-02.md`. LOG KEY of this read: design file blob 40a5800a6c82dfef7d6e80f4a2b543a223e367e3.
Command: `fa dcf walkforward --version6 --blind-read-of-record --placebo-runs 5000 --cache fa-data --cuts-file v6_cut_ciks_2026-12-02.csv --out blind_read.md`
Placebo runs N = 5000 for each placebo (the placebo of the cut and the persistent placebo), seeds 1 to 5000; for the critical values of V1 (in-cut and persistent, each V1 form), as in the power cell. N from the N run of amendment 2. N is a required option of the command: it has no default.

## Size floor
Floor line: under the size floor (a fact of size; the verdict lines below are read as for a table at the floor).
| start year | names in the two upper float thirds | against the floor of 1282 | n of V1 (selected points with a return) |
|---|---|---|---|
| 2011 | 370 | under the floor; not a cut of the table (amendment 1): a description | - |
| 2012 | 878 | under the floor | 779 |
| 2013 | 1038 | under the floor | 934 |
| 2014 | 957 | under the floor | 875 |
| 2015 | 946 | under the floor | 868 |
Cut 2012: n of V1 779. The power was computed for n = 790; the read has n = 779.

## Pass table
| part | rule | result | verdict |
|---|---|---|---|
| S survivorship | the candidate list is the committed file of `--cuts-file` (tracked by git, unchanged against HEAD), and in each blind cut at least 10% of the candidates have no ticker folder in the store today (amendment 3 b) | list committed: yes; 2011: 1349 candidates, 657 not a ticker now (48.7%), 901 with no price file; 2012: 6099 candidates, 4985 not a ticker now (81.7%), 5552 with no price file; 2013: 6746 candidates, 5565 not a ticker now (82.5%), 6165 with no price file; 2014: 6752 candidates, 5518 not a ticker now (81.7%), 6149 with no price file; 2015: 6687 candidates, 5395 not a ticker now (80.7%), 6061 with no price file | PASS |
| P point in time | the poison run (facts filed after f times 1000, proxy rows and share counts filed after f times 40) and the truncation run (proxy rows and share counts filed after f dropped) give the same points, reasons and signals | 27633 points and 11 tables compared in the poison run, 0 differences; truncation: 0 differences | PASS |
| H placebo | the mean of the placebo means is inside 2 standard errors of 0, in the low run and in the high run | low: mean -0.0002, standard error 0.0002; high: mean -0.0001, standard error 0.0002 | PASS |
| B bands | the T1 band rule in at least 80% of the cells of the cuts of the table (cut 2011 is printed, marked "seen 2026-12-02", and not counted: 0 cells) | 6 of 24 cells | FAIL |
| V1 rank (the two upper thirds, 1-year excess return, 3 Newey-West lags) | mean above 0 and above the 95th percentile of the placebo means; the Newey-West t and the two-way cluster t each above the 95th percentile of the same t over the 5000 placebo runs (the larger of the two placebos); both exit bounds give the same verdict | low bound: mean +0.053; V1 mean rank correlation 0.053 against 0.035 (cut 0.028, persistent 0.035); V1 Newey-West t (3 lags) 2.075 against 4.871 (cut 4.601, persistent 4.871); V1 two-way cluster t 1.289 against 2.243 (cut 2.243, persistent 2.103) (FAIL). High bound: mean +0.051; V1 mean rank correlation 0.051 against 0.036 (cut 0.028, persistent 0.036); V1 Newey-West t (3 lags) 1.903 against 4.960 (cut 4.503, persistent 4.960); V1 two-way cluster t 1.217 against 2.285 (cut 2.285, persistent 2.210) (FAIL) | FAIL |
| TOTAL | S, P, H, B and V1 all pass (V2 and V3 are outside the TOTAL) | S PASS, P PASS, H PASS, B FAIL, V1 FAIL | FAIL |

V1 failed. If the top fifth had an edge of 26.9 x s90 percent a year or more (at s90 = 0.083: about 2.2% a year, a sleeve advantage of about 1.8 to 2.0 points a year after cost and drag), the test would have passed in 9 of 10 cases; so an edge of that size is unlikely.

S: The 10% line is a check against a list of survivors, not a close test; the candidates come mostly from the _cik folders, so the share of companies with no ticker today is far above 10%.

## V2 and V3 (their own lines; outside the TOTAL)
- V2 (low bound; the top fifth of the selected points less the equal weight, 1 year): positive in 50% of 4 cuts, mean excess -64.3%; V2 Newey-West t (1 lag) -2.073 against 1.575 (cut 1.054, persistent 1.575): FAIL.
- V3 (low bound; against free cash flow yield; the 1-year excess return in the slot, 3 lags): mean difference +0.003; V3 paired Newey-West t, free cash flow yield 0.151 against 5.233 (cut 4.630, persistent 5.233): not beaten.
- V3 (low bound; against earnings yield; the 1-year excess return in the slot, 3 lags): mean difference +0.025; V3 paired Newey-West t, earnings yield 2.081 against 5.370 (cut 4.851, persistent 5.370): not beaten.
- V3 (low bound; against book to price; the 1-year excess return in the slot, 3 lags): mean difference +0.075; V3 paired Newey-West t, book to price 8.534 against 5.629 (cut 4.680, persistent 5.629): beaten.
- V2 (high bound; the top fifth of the selected points less the equal weight, 1 year): positive in 50% of 4 cuts, mean excess -64.1%; V2 Newey-West t (1 lag) -2.061 against 1.570 (cut 1.054, persistent 1.570): FAIL.
- V3 (high bound; against free cash flow yield; the 1-year excess return in the slot, 3 lags): mean difference +0.001; V3 paired Newey-West t, free cash flow yield 0.052 against 5.204 (cut 4.684, persistent 5.204): not beaten.
- V3 (high bound; against earnings yield; the 1-year excess return in the slot, 3 lags): mean difference +0.036; V3 paired Newey-West t, earnings yield 4.454 against 5.030 (cut 4.791, persistent 5.030): not beaten.
- V3 (high bound; against book to price; the 1-year excess return in the slot, 3 lags): mean difference +0.072; V3 paired Newey-West t, book to price 8.253 against 5.513 (cut 4.490, persistent 5.513): beaten.

## V1 descriptions (no placebo, no verdict)
| population | low bound: mean rank correlation, Newey-West t (3 lags), cuts | high bound: mean rank correlation, Newey-West t (3 lags), cuts |
|---|---|---|
| the two upper float thirds (the decision population) | +0.053, 2.07, 4 | +0.051, 1.90, 4 |
| all points that stay (a description) | +0.016, 1.49, 4 | +0.022, 2.12, 4 |
| the lower float third (a description) | +0.007, 0.41, 4 | +0.027, 1.54, 4 |

3-year return in the slot (printed, not deciding; the 3-year windows overlap):
| population | low bound | high bound |
|---|---|---|
| the two upper float thirds (the decision population) | +0.002, 0.10, 4 | +0.003, 0.14, 4 |
| all points that stay (a description) | +0.004, 0.44, 4 | +0.015, 1.86, 4 |
| the lower float third (a description) | -0.013, -0.68, 4 | +0.019, 1.17, 4 |

Rank correlation of each cut (selected points, 1-year excess return):
- low bound: cut 2012: n 779, +0.099; cut 2013: n 934, +0.138; cut 2014: n 875, -0.036; cut 2015: n 868, +0.011
- high bound: cut 2012: n 779, +0.100; cut 2013: n 934, +0.136; cut 2014: n 875, -0.036; cut 2015: n 868, +0.003

## Returns and exits of the selected points (1 year)
| start year | selected points | with a return t1 to t2 | exits (merger / Form 25 only / failure / other) | split flagged, left out | missing, left out |
|---|---|---|---|---|---|
| 2011 | 370 | 317 | 6 (5 / 1 / 0 / 0) | 6 | 41 |
| 2012 | 878 | 744 | 35 (27 / 7 / 1 / 0) | 14 | 85 |
| 2013 | 1038 | 904 | 30 (24 / 6 / 0 / 0) | 19 | 85 |
| 2014 | 957 | 833 | 42 (37 / 5 / 0 / 0) | 12 | 70 |
| 2015 | 946 | 817 | 51 (43 / 7 / 1 / 0) | 6 | 72 |
Exits with a return to the last price set to 0 for lack of a number (no clean count at an end: 0; a split flag at the last row: 0). Cut 2011 is left out of the V1 description rows, the 3-year rows and the control row (it is not a cut of the table, amendment 1; its B row was seen on 2026-12-02).
The two bounds (amendment 3 a; M5, `analysis/macro/2026-11-30-delisting-returns.md`), the last return of a point whose company left before the end of its window, chained after the return to its last price: a merger -30% (low) and +2% (high); a Form 25 only exit -100% and +0%; a failure -100% and -30%; another exit -100% and +0%. The exit classes are those of PR 427: 8-K item 2.01 merger, item 1.03 failure, Form 25 only, and the rest (Form 15, no exit form) other. the deal price is not read; every merger takes the bounds of the table.

## Month groups (selected points, by start year and start month)
- 2011: month 03: 1, month 05: 3, month 06: 248, month 07: 55, month 08: 4, month 09: 8, month 10: 9, month 11: 8, month 12: 34 (6 groups under 30 points take their calendar quarter)
- 2012: month 01: 8, month 02: 12, month 03: 44, month 04: 18, month 05: 5, month 06: 623, month 07: 65, month 08: 8, month 09: 24, month 10: 10, month 11: 9, month 12: 52 (8 groups under 30 points take their calendar quarter)
- 2013: month 01: 11, month 02: 16, month 03: 57, month 04: 19, month 05: 6, month 06: 751, month 07: 19, month 08: 48, month 09: 34, month 10: 13, month 11: 14, month 12: 50 (7 groups under 30 points take their calendar quarter)
- 2014: month 01: 12, month 02: 15, month 03: 52, month 04: 17, month 05: 12, month 06: 681, month 07: 23, month 08: 45, month 09: 31, month 10: 10, month 11: 15, month 12: 44 (7 groups under 30 points take their calendar quarter)
- 2015: month 01: 18, month 02: 13, month 03: 42, month 04: 22, month 05: 12, month 06: 652, month 07: 72, month 08: 27, month 09: 25, month 10: 11, month 11: 12, month 12: 40 (8 groups under 30 points take their calendar quarter)

## Cells of part B (revenue and free cash flow, row of record, T+1 to T+3)
| cut | series | horizon | n | below P10 | inside | above P90 | rule | note |
|---|---|---|---|---|---|---|---|---|
| 2012 | revenue | T+1 | 231 | 10.0% | 78.8% | 11.3% | ok |  |
| 2012 | revenue | T+2 | 231 | 10.4% | 78.8% | 10.8% | ok |  |
| 2012 | revenue | T+3 | 231 | 11.7% | 75.3% | 13.0% | ok |  |
| 2012 | free cash flow | T+1 | 230 | 18.3% | 76.5% | 5.2% | FAILS |  |
| 2012 | free cash flow | T+2 | 230 | 12.6% | 80.0% | 7.4% | ok |  |
| 2012 | free cash flow | T+3 | 230 | 16.1% | 76.1% | 7.8% | FAILS |  |
| 2013 | revenue | T+1 | 584 | 11.5% | 84.1% | 4.5% | FAILS |  |
| 2013 | revenue | T+2 | 584 | 11.8% | 82.5% | 5.7% | ok |  |
| 2013 | revenue | T+3 | 584 | 17.3% | 79.1% | 3.6% | FAILS |  |
| 2013 | free cash flow | T+1 | 584 | 14.9% | 81.0% | 4.1% | FAILS |  |
| 2013 | free cash flow | T+2 | 583 | 15.1% | 81.3% | 3.6% | FAILS |  |
| 2013 | free cash flow | T+3 | 581 | 17.0% | 79.9% | 3.1% | FAILS |  |
| 2014 | revenue | T+1 | 1192 | 11.2% | 81.5% | 7.3% | ok |  |
| 2014 | revenue | T+2 | 1192 | 16.8% | 75.8% | 7.5% | FAILS |  |
| 2014 | revenue | T+3 | 1192 | 19.5% | 72.8% | 7.7% | FAILS |  |
| 2014 | free cash flow | T+1 | 1191 | 19.7% | 76.9% | 3.4% | FAILS |  |
| 2014 | free cash flow | T+2 | 1188 | 17.5% | 77.9% | 4.6% | FAILS |  |
| 2014 | free cash flow | T+3 | 1184 | 16.8% | 79.3% | 3.9% | FAILS |  |
| 2015 | revenue | T+1 | 1422 | 19.5% | 74.8% | 5.6% | FAILS |  |
| 2015 | revenue | T+2 | 1422 | 21.0% | 72.2% | 6.8% | FAILS |  |
| 2015 | revenue | T+3 | 1422 | 17.2% | 75.5% | 7.3% | FAILS |  |
| 2015 | free cash flow | T+1 | 1415 | 18.2% | 76.6% | 5.2% | FAILS |  |
| 2015 | free cash flow | T+2 | 1411 | 15.5% | 79.9% | 4.5% | FAILS |  |
| 2015 | free cash flow | T+3 | 1404 | 17.1% | 78.1% | 4.8% | FAILS |  |

## Control row (the closes of the survivors; a report, not a decision; computed inside this logged read only)
The same V1 (selected points, 1-year excess return, 3 lags, no placebo) on the 0 selected survivors with closes at both ends: mean rank correlation n/a, Newey-West t n/a, over 0 cuts.

## Limits
- Every return is a proxy return (the float over the cover share count). The level of the proxy is below the close for small floats (affiliate shares); the two upper float thirds are the remedy of design 3b item 6.
- The exits are two bounds, not a measure: V1 decides only when both bounds agree. The exit classes have known limits (the acquirer also files item 2.01; an item filed before the last 10-K is not counted).
- The cuts are start years; the 1-year windows of successive float dates do not overlap. The Newey-West lags are 3, as in the power cell.
- The model uses the default beta in all years (`run_model` gives no market index), so the beta is the same in the seen and the blind years. The refusal for "no fixed point of the equity weight" (the share for each cut is in the counts below) reads no price after f and no fact filed after f (test `the_fixed_point_reads_no_price_or_fact_filed_after_f`).
- The F7 fallback can take a count kind with a price spike as the neighbour; this is a conservative choice (it flags more, not less).

---

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are blind: this page has counts only. The code computes no price move, no signal statistic and no rank statistic.

The universe rule. A point leaves at the first rule that it fails, in this order:
- (a) listed at f (amendments 5 and 6): of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f, the latest must be an 8-A12B (an 8-A12B/A is neither a start nor an end). When the latest is a 25, 25-NSE or 15-12B, the point is listed if the 10-K of f has a file number that starts 001-, else it is out (amendment 7, rule 1). With no such form, the 10-K of f must have a file number that starts 001-. No ticker folder and no exchange of today is read. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.
- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.
- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.
- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.
- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).

| line | 2011 | 2012 | 2013 | 2014 | 2015 |
|---|---|---|---|---|---|
| candidates (one point for each CIK) | 1349 | 6099 | 6746 | 6752 | 6687 |
| candidate CIKs with a filing list in the store | 1349 of 1349 | 6099 of 6099 | 6746 of 6746 | 6752 of 6752 | 6687 of 6687 |
| listed at f by the dated rule | 1015 | 2920 | 3119 | 3264 | 3474 |
| &nbsp;&nbsp;of which: kept by the form branch (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is an 8-A12B) | 513 | 1755 | 1896 | 2043 | 2227 |
| &nbsp;&nbsp;of which: kept by the 001- branch (no such form on or before f; the 10-K of f has a file number that starts 001-) | 137 | 357 | 372 | 357 | 373 |
| &nbsp;&nbsp;of which: kept by rule 1 of amendment 7 (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is a 25, 25-NSE or 15-12B; the 10-K of f has a file number that starts 001-) | 365 | 808 | 851 | 864 | 874 |
| left: no listing form on or before f (and the 10-K of f has a 000- number, another one, or none) | 320 | 3081 | 3526 | 3391 | 3129 |
| &nbsp;&nbsp;of which: the 001- branch drops, in the lower / middle / upper float third of the cut | 164 / 78 / 78 | 1601 / 995 / 485 | 1832 / 1175 / 519 | 1827 / 1072 / 492 | 1773 / 923 / 433 |
| left: delisted at f, amendment 7 (the latest listing form on or before f is a 25, 25-NSE or 15-12B, and the 10-K of f has no 001- number) | 14 | 98 | 101 | 97 | 84 |
| &nbsp;&nbsp;of which: listed by rule 1 (amendment 7) after a Form 25 or 25-NSE (not a 15-12B) while the 10-K of f has a 001- number (a delisting of one class only), in the lower / middle / upper float third of the cut | 62 / 96 / 138 | 116 / 173 / 392 | 93 / 191 / 421 | 87 / 194 / 429 | 97 / 191 / 427 |
| left: no filing list in the store (CIK in the exception file) | 0 | 0 | 0 | 0 | 0 |
| points with an 8-A12B/A or a second 8-A12B on or before f | 562 | 1208 | 1287 | 1304 | 1328 |
| points where an 8-A12B and a 25, 25-NSE or 15-12B have the same filing date as the latest listing form on or before f (the tie that the order of the file decides; the rule is not changed) | 19 | 99 | 99 | 101 | 94 |
| points whose cut from t1 (year of t1 minus 1) differs from the cut of f (year of f minus 1) | 143 | 475 | 1243 | 1133 | 970 |
| self-check of the 001- convention (a count, it decides nothing): points with no listing form on or before f and an exchange of today in NYSE / Nasdaq / NYSE American; of these, with a 001- number | 235; 82 | 762; 164 | 802; 170 | 802; 169 | 812; 185 |
| old rule (undated), for comparison: left (a) no listing sign (a ticker folder, an exchange now, or a listing form of any date) | 26 | 1725 | 2205 | 2156 | 1998 |
| old rule (undated), for comparison: listing evidence dated on or before f | 921 | 2713 | 2899 | 3052 | 3229 |
| old rule (undated), for comparison: listed now only (no listing form by f) | 217 | 736 | 777 | 777 | 788 |
| old rule (undated), for comparison: an 8-A12B after f only | 44 | 232 | 218 | 187 | 150 |
| old rule (undated), for comparison: a Form 25 or 15-12B after f only | 141 | 693 | 647 | 580 | 522 |
| left: (a) not listed at f (the dated listing rule: the three rows above) | 334 | 3179 | 3627 | 3488 | 3213 |
| left: no facts file in the store | 0 | 0 | 0 | 0 | 0 |
| left: facts with no us-gaap part | 0 | 0 | 0 | 0 | 0 |
| left: no 10-K observation at f (amendment, or filing lag outside 0 to 400 days) | 14 | 74 | 61 | 70 | 60 |
| left: (b) class bank | 55 | 217 | 252 | 249 | 276 |
| left: (b) class insurer | 39 | 69 | 69 | 84 | 90 |
| left: (b) class utility | 53 | 91 | 93 | 95 | 95 |
| left: (b) class real estate | 49 | 119 | 140 | 160 | 181 |
| left: (b) class fund | 4 | 14 | 14 | 17 | 17 |
| left: (b) class other | 0 | 0 | 0 | 0 | 0 |
| left: (c) the model refuses the company | 222 | 934 | 825 | 1057 | 1244 |
| &nbsp;&nbsp;of which: history too short | 58 | 615 | 374 | 354 | 404 |
| &nbsp;&nbsp;of which: missing capex | 21 | 55 | 78 | 86 | 88 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents | 1 | 2 | 3 | 0 | 1 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents+shares_diluted | 0 | 0 | 0 | 0 | 2 |
| &nbsp;&nbsp;of which: missing capex+shares_diluted | 2 | 7 | 4 | 3 | 4 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents | 4 | 5 | 11 | 17 | 14 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents+shares_diluted | 0 | 1 | 0 | 1 | 1 |
| &nbsp;&nbsp;of which: missing operating_cash_flow | 0 | 0 | 0 | 1 | 1 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex | 0 | 0 | 0 | 2 | 3 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents | 1 | 1 | 1 | 1 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents+shares_diluted | 0 | 1 | 1 | 1 | 3 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+shares_diluted | 0 | 0 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing shares_diluted | 14 | 66 | 65 | 81 | 87 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: no convergence | 0 | 0 | 1 | 0 | 0 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: the model equity is not positive | 43 | 178 | 287 | 509 | 635 |
| &nbsp;&nbsp;of which: no table cell | 78 | 3 | 0 | 0 | 1 |
| left: (c) the model value is not above 0 | 5 | 16 | 38 | 19 | 23 |
| left: (d) no share count for the float date | 15 | 51 | 52 | 62 | 54 |
| left: (d) scale flag (float_huge, float_units or price_range) | 5 | 15 | 12 | 7 | 7 |
| left: (d) scale flag price_jump only | 0 | 4 | 7 | 9 | 8 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 23 / 10 / 10 | 11 / 111 / 56 | 22 / 164 / 102 | 60 / 309 / 140 | 84 / 389 / 162 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 |
| equity-weight refusals as a share of the candidates | 3.2 % (43 of 1349) | 2.9 % (178 of 6099) | 4.3 % (288 of 6746) | 7.5 % (509 of 6752) | 9.5 % (635 of 6687) |
| check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0 | - | - | 54 | 105 | 143 |
| check: the 2012 table: refused for the equity weight again | - | - | 234 | 404 | 492 |
| check: the 2012 table: refused for another reason | - | - | 0 | 0 | 0 |
| with a model (rules a to c) | 574 | 1386 | 1627 | 1513 | 1488 |
| with a proxy (all four rules) | 554 | 1316 | 1556 | 1435 | 1419 |
| in the two upper float thirds | 370 | 878 | 1038 | 957 | 946 |
| size floor (1282 names in each cut) | under the floor | under the floor | under the floor | under the floor | under the floor |

Floor line: under the size floor; it does not decide.

Limits:
- Most companies that were listed before electronic filing (about 1996), many of them old and large NYSE and Nasdaq companies, have no 8-A12B on EDGAR; under the form branch they are out whether they later died or survived, and the 001- branch keeps only those whose 10-K has a 001- file number. The blind table is therefore not a test of the companies that the rule drops. This is a limit of scope, not a bias.
- The filing list gives the form type only, not the class of the security: any 8-A12B counts, and a 25, 25-NSE or 15-12B ends the listing whatever its class. Two forms of one date keep the order of the file.
- The filing lists hold every page of the SEC list of each candidate (back to 1994). A listing form filed before EDGAR (about 1996) is not in them; such a company is decided by the 001- branch.
- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines "of which" say which companies the model removes, by the reason of its refusal.
- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.
