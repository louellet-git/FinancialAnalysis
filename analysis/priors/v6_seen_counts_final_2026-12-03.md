Status: NOT VALIDATED (Quality and Risk gate G-A). Code: d32f7ac (branch claude/v6-harness). Store: the filing lists of every candidate, fetched 2026-12-03 (docs/DATA-SOURCES.md).
Command: `fa dcf walkforward --version6 --counts-only --seen-persistence --no-form-points <file> --cache <store> --cuts-file analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`.

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are SEEN years (design 3b item 3: the years 2017 to 2026 were seen), not blind. The size floor is a rule of the blind table and is not applied here.
The check "the 2012 table" did not run: no point of start year 2012.
Candidate list: `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, 34362 rows, 33653 points after the first-f rule, 6570 CIKs, 1767 survivors in the store.
Store commit: 54967b1b6f953c374c187b0bc16ae985c52d3b82. Code commit: d32f7ac38ebdcb973af4ec0b1231b3800b4045ca.
Run time: 245 s.

The universe rule. A point leaves at the first rule that it fails, in this order:
- (a) listed at f (amendments 5 and 6): of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f, the latest must be an 8-A12B (an 8-A12B/A is neither a start nor an end). With no such form, the 10-K of f must have a file number that starts 001-. No ticker folder and no exchange of today is read. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.
- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.
- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.
- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.
- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).

| line | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 |
|---|---|---|---|---|---|---|---|
| candidates (one point for each CIK) | 5787 | 5314 | 4914 | 4606 | 4487 | 4372 | 4173 |
| candidate CIKs with a filing list in the store | 5787 of 5787 | 5314 of 5314 | 4914 of 4914 | 4606 of 4606 | 4487 of 4487 | 4372 of 4372 | 4173 of 4173 |
| listed at f by the dated rule | 2528 | 2401 | 2250 | 2152 | 2140 | 2118 | 2022 |
| &nbsp;&nbsp;of which: kept by the form branch (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is an 8-A12B) | 2180 | 2082 | 1943 | 1862 | 1869 | 1851 | 1777 |
| &nbsp;&nbsp;of which: kept by the 001- branch (no such form on or before f; the 10-K of f has a file number that starts 001-) | 348 | 319 | 307 | 290 | 271 | 267 | 245 |
| left: no listing form on or before f (and the 10-K of f has a 000- number, another one, or none) | 2357 | 2005 | 1731 | 1523 | 1428 | 1288 | 1163 |
| &nbsp;&nbsp;of which: the 001- branch drops, in the lower / middle / upper float third of the cut | 1413 / 604 / 340 | 1202 / 511 / 292 | 1035 / 446 / 250 | 902 / 406 / 215 | 866 / 355 / 207 | 808 / 306 / 174 | 704 / 295 / 164 |
| left: delisted at f (the latest listing form on or before f is a 25, 25-NSE or 15-12B) | 902 | 908 | 933 | 931 | 919 | 966 | 988 |
| left: no filing list in the store (CIK in the exception file) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| points with an 8-A12B/A or a second 8-A12B on or before f | 1315 | 1325 | 1296 | 1294 | 1300 | 1305 | 1317 |
| points whose cut from t1 (year of t1 minus 1) differs from the cut of f (year of f minus 1) | 786 | 651 | 587 | 571 | 525 | 475 | 430 |
| self-check of the 001- convention (a count, it decides nothing): points with no listing form on or before f and an exchange of today in NYSE / Nasdaq / NYSE American; of these, with a 001- number | 781; 191 | 768; 194 | 744; 191 | 729; 202 | 693; 201 | 654; 207 | 625; 198 |
| old rule (undated), for comparison: left (a) no listing sign (a ticker folder, an exchange now, or a listing form of any date) | 1418 | 1166 | 971 | 825 | 792 | 736 | 654 |
| old rule (undated), for comparison: listing evidence dated on or before f | 3125 | 3029 | 2913 | 2827 | 2818 | 2849 | 2794 |
| old rule (undated), for comparison: listed now only (no listing form by f) | 756 | 744 | 721 | 705 | 670 | 631 | 604 |
| old rule (undated), for comparison: an 8-A12B after f only | 104 | 69 | 56 | 44 | 33 | 18 | 11 |
| old rule (undated), for comparison: a Form 25 or 15-12B after f only | 384 | 306 | 253 | 205 | 174 | 138 | 110 |
| left: (a) not listed at f (the dated listing rule: the three rows above) | 3259 | 2913 | 2664 | 2454 | 2347 | 2254 | 2151 |
| left: no facts file in the store | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: facts with no us-gaap part | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: no 10-K observation at f (amendment, or filing lag outside 0 to 400 days) | 29 | 29 | 16 | 16 | 26 | 17 | 9 |
| left: (b) class bank | 212 | 199 | 177 | 164 | 171 | 155 | 149 |
| left: (b) class insurer | 51 | 47 | 47 | 45 | 40 | 38 | 37 |
| left: (b) class utility | 47 | 43 | 38 | 38 | 35 | 34 | 32 |
| left: (b) class real estate | 111 | 102 | 101 | 95 | 96 | 84 | 76 |
| left: (b) class fund | 13 | 11 | 12 | 11 | 6 | 3 | 11 |
| left: (b) class other | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: (c) the model refuses the company | 1034 | 973 | 902 | 868 | 847 | 867 | 845 |
| &nbsp;&nbsp;of which: history too short | 319 | 284 | 236 | 199 | 201 | 201 | 187 |
| &nbsp;&nbsp;of which: missing capex | 60 | 60 | 50 | 63 | 76 | 79 | 88 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: missing capex+shares_diluted | 10 | 13 | 9 | 5 | 6 | 6 | 2 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents | 9 | 6 | 3 | 2 | 3 | 0 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow | 1 | 1 | 0 | 2 | 1 | 1 | 2 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex | 2 | 1 | 1 | 1 | 1 | 1 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents | 0 | 2 | 1 | 1 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing shares_diluted | 82 | 79 | 87 | 78 | 69 | 40 | 28 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: no convergence | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: the model equity is not positive | 550 | 527 | 514 | 517 | 490 | 538 | 538 |
| left: (c) the model value is not above 0 | 35 | 31 | 14 | 8 | 20 | 29 | 22 |
| left: (d) no share count for the float date | 24 | 22 | 17 | 12 | 17 | 13 | 4 |
| left: (d) scale flag (float_huge, float_units or price_range) | 3 | 3 | 4 | 3 | 6 | 10 | 10 |
| left: (d) scale flag price_jump only | 7 | 2 | 4 | 8 | 6 | 9 | 4 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 126 / 325 / 99 | 155 / 275 / 97 | 158 / 269 / 88 | 171 / 240 / 106 | 162 / 203 / 125 | 176 / 227 / 135 | 225 / 203 / 110 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| equity-weight refusals as a share of the candidates | 9.5 % (550 of 5787) | 9.9 % (527 of 5314) | 10.5 % (515 of 4914) | 11.2 % (517 of 4606) | 10.9 % (490 of 4487) | 12.3 % (538 of 4372) | 12.9 % (538 of 4173) |
| check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0 | - | - | - | - | - | - | - |
| check: the 2012 table: refused for the equity weight again | - | - | - | - | - | - | - |
| check: the 2012 table: refused for another reason | - | - | - | - | - | - | - |
| with a model (rules a to c) | 996 | 966 | 943 | 907 | 899 | 891 | 841 |
| with a proxy (all four rules) | 962 | 939 | 918 | 884 | 870 | 859 | 823 |
| in the two upper float thirds | 642 | 626 | 612 | 590 | 580 | 573 | 549 |

Floor line: not applied (seen start years; the size floor is a rule of the blind table).

Limits:
- Most companies that were listed before electronic filing (about 1996), many of them old and large NYSE and Nasdaq companies, have no 8-A12B on EDGAR; under the form branch they are out whether they later died or survived, and the 001- branch keeps only those whose 10-K has a 001- file number. The blind table is therefore not a test of the companies that the rule drops. This is a limit of scope, not a bias.
- The filing list gives the form type only, not the class of the security: any 8-A12B counts, and a 25, 25-NSE or 15-12B ends the listing whatever its class. Two forms of one date keep the order of the file.
- The filing lists hold every page of the SEC list of each candidate (back to 1994). A listing form filed before EDGAR (about 1996) is not in them; such a company is decided by the 001- branch. (This line is corrected after the run: the run printed an older text that said the pages reach 2009 to 2020 only, which was false for this store.)
- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines "of which" say which companies the model removes, by the reason of its refusal.
- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.

## Equity-weight refusals among the candidates, for each seen start year

| start year | candidates | equity-weight refusals (lower / middle / upper float third) | share of the candidates |
|---|---|---|---|
| 2017 | 5787 | 550 (126 / 325 / 99) | 9.5% |
| 2018 | 5314 | 527 (155 / 275 / 97) | 9.9% |
| 2019 | 4914 | 515 (158 / 269 / 88) | 10.5% |
| 2020 | 4606 | 517 (171 / 240 / 106) | 11.2% |
| 2021 | 4487 | 490 (162 / 203 / 125) | 10.9% |
| 2022 | 4372 | 538 (176 / 227 / 135) | 12.3% |
| 2023 | 4173 | 538 (225 / 203 / 110) | 12.9% |

The blind years 2011 to 2015 (`analysis/priors/v6_counts_2026-12-03.md`): 2.3% in 2012 up to 13.1% in 2015.

## Rank persistence on the harness points (seen start years 2017 to 2023; returns of seen years)

Population: the points that pass the universe rule (listing, standard template, a model at f, a clean proxy at t0) and lie in the two upper float thirds of their cut (design 3b item 6, step 2). Statistic as `fa dcf float-proxy persistence`: the 1-year proxy return t1 to t2 (a later float date within 365 +- 45 days; a split-flagged point is left out), the excess over the equal weight of the start month (a month with fewer than 30 points takes its calendar quarter; the groups are made inside the points of the list), the Spearman between adjacent start years for the same companies, the mean over the pairs.

points by start year (stay after the universe rule / in the two upper thirds / of them with a return t1 to t2): 2017: 962 / 642 / 562, 2018: 939 / 626 / 522, 2019: 918 / 612 / 527, 2020: 884 / 590 / 533, 2021: 870 / 580 / 516, 2022: 859 / 573 / 514, 2023: 823 / 549 / 502
split-flagged points left out (selected points): 26

Floor points (the selected points) by the 1-year return of the read (`wf_v6::return_of`; counts only, no return value is printed):

| start year | floor points | 1-year proxy return | exit return (no later float row: the read gives it an amendment 3 bound) | split flagged | missing | usable for the read (return or exit, no split) | share usable / floor points |
|---|---|---|---|---|---|---|---|
| 2017 | 642 | 562 | 28 | 2 | 50 | 590 | 0.9190 |
| 2018 | 626 | 522 | 31 | 4 | 69 | 553 | 0.8834 |
| 2019 | 612 | 527 | 20 | 3 | 62 | 547 | 0.8938 |
| 2020 | 590 | 533 | 15 | 5 | 37 | 548 | 0.9288 |
| 2021 | 580 | 516 | 17 | 3 | 44 | 533 | 0.9190 |
| 2022 | 573 | 514 | 17 | 4 | 38 | 531 | 0.9267 |
| 2023 | 549 | 502 | 10 | 5 | 32 | 512 | 0.9326 |

The lowest share over the seen start years: 0.8834 (start year 2018); floor(lowest share x 1282) = 1132.

| pair | n (two upper thirds) | Spearman (two upper thirds) | n (all that stay) | Spearman (all that stay) |
|---|---|---|---|---|
| 2017-2018 | 457 | 0.097 | 673 | 0.214 |
| 2018-2019 | 444 | 0.179 | 642 | 0.350 |
| 2019-2020 | 447 | -0.322 | 629 | 0.429 |
| 2020-2021 | 427 | -0.172 | 611 | -0.366 |
| 2021-2022 | 421 | 0.005 | 594 | -0.037 |
| 2022-2023 | 439 | 0.232 | 625 | 0.043 |
| mean of the pairs | (6 pairs) | 0.003 | (6 pairs) | 0.106 |
| standard deviation of the pairs (n - 1) | | 0.214 | | 0.291 |
| comparison: all companies of the store (`fa dcf float-proxy persistence`, 2017 to 2023) | | 0.152 | | |

Negative pairs, two upper thirds: 2019-2020 (-0.322), 2020-2021 (-0.172). Negative pairs, all that stay: 2020-2021 (-0.366), 2021-2022 (-0.037).

Groups: two upper thirds: 13 month groups kept (2755 points), 71 small month groups (921 points) in 28 quarter groups. All that stay: 34 month groups kept (4793 points), 50 small month groups (529 points) in 27 quarter groups.

Diagnostics of the difference between the two populations (they decide nothing). A: the companies of the two upper thirds with the excess of the groups of all that stay (the same population, the other groups). B: the points of the two upper thirds in the month groups with at least 30 points only (no quarter group).

| pair | n (A) | Spearman (A) | n (B) | Spearman (B) |
|---|---|---|---|---|
| 2017-2018 | 457 | 0.269 | 309 | 0.047 |
| 2018-2019 | 444 | 0.419 | 300 | 0.301 |
| 2019-2020 | 447 | 0.422 | 317 | -0.341 |
| 2020-2021 | 427 | -0.397 | 319 | -0.179 |
| 2021-2022 | 421 | -0.037 | 310 | -0.013 |
| 2022-2023 | 439 | 0.034 | 327 | 0.249 |
| mean of the pairs | | 0.118 (sd 0.317) | | 0.011 (sd 0.246) |
