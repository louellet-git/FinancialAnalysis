Status: NOT VALIDATED (Quality and Risk, amendment 7 item 3, steps 2 and 3). The seen counts under rule 1 of amendment 7 (start years 2017 to 2023, seen). Run 2026-12-03 19:40:31 UTC, 300 s, code c34151b, store fa-data 82d5140. The page before rule 1 is `v6_seen_counts_final_2026-12-03.md`. The command is the same as for that page, so this page also has the seen usable share and the seen rank persistence; Quality and Risk gates them in step 3, after the counts of step 2.
Correction (Quality and Risk, step 3): the line "floor(lowest share x 1282) = 1153" below uses a stale base. By amendment 4 and the recount rule the base is the smallest blind count of the two upper float thirds (878, `v6_counts_amend7_2026-12-03.md`), so n = floor(878 x 0.9000) = 790. The code no longer prints that product (fixed in the next commit after this page).
Command: `fa dcf walkforward --version6 --counts-only --seen-persistence --no-form-points <file> --cache <store> --cuts-file analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`.

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are SEEN years (design 3b item 3: the years 2017 to 2026 were seen), not blind. The size floor is a rule of the blind table and is not applied here.
The check "the 2012 table" did not run: no point of start year 2012.
Candidate list: `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, 34362 rows, 33653 points after the first-f rule, 6570 CIKs, 1767 survivors in the store.
Store commit: 82d5140e24c2c4d6ef01d6474103dff283c65394. Code commit: c34151b2a1c4186a9170e649dc3a3c13a0ba94f4.
Run time: 297 s.

The universe rule. A point leaves at the first rule that it fails, in this order:
- (a) listed at f (amendments 5 and 6): of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f, the latest must be an 8-A12B (an 8-A12B/A is neither a start nor an end). When the latest is a 25, 25-NSE or 15-12B, the point is listed if the 10-K of f has a file number that starts 001-, else it is out (amendment 7, rule 1). With no such form, the 10-K of f must have a file number that starts 001-. No ticker folder and no exchange of today is read. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.
- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.
- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.
- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.
- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).

| line | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 |
|---|---|---|---|---|---|---|---|
| candidates (one point for each CIK) | 5787 | 5314 | 4914 | 4606 | 4487 | 4372 | 4173 |
| candidate CIKs with a filing list in the store | 5787 of 5787 | 5314 of 5314 | 4914 of 4914 | 4606 of 4606 | 4487 of 4487 | 4372 of 4372 | 4173 of 4173 |
| listed at f by the dated rule | 3367 | 3249 | 3123 | 3028 | 3011 | 3042 | 2949 |
| &nbsp;&nbsp;of which: kept by the form branch (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is an 8-A12B) | 2180 | 2082 | 1943 | 1862 | 1869 | 1851 | 1777 |
| &nbsp;&nbsp;of which: kept by the 001- branch (no such form on or before f; the 10-K of f has a file number that starts 001-) | 348 | 319 | 307 | 290 | 271 | 267 | 245 |
| &nbsp;&nbsp;of which: kept by rule 1 of amendment 7 (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is a 25, 25-NSE or 15-12B; the 10-K of f has a file number that starts 001-) | 839 | 848 | 873 | 876 | 871 | 924 | 927 |
| left: no listing form on or before f (and the 10-K of f has a 000- number, another one, or none) | 2357 | 2005 | 1731 | 1523 | 1428 | 1288 | 1163 |
| &nbsp;&nbsp;of which: the 001- branch drops, in the lower / middle / upper float third of the cut | 1413 / 604 / 340 | 1202 / 511 / 292 | 1035 / 446 / 250 | 902 / 406 / 215 | 866 / 355 / 207 | 808 / 306 / 174 | 704 / 295 / 164 |
| left: delisted at f, amendment 7 (the latest listing form on or before f is a 25, 25-NSE or 15-12B, and the 10-K of f has no 001- number) | 63 | 60 | 60 | 55 | 48 | 42 | 61 |
| &nbsp;&nbsp;of which: listed by rule 1 (amendment 7) after a Form 25 or 25-NSE (not a 15-12B) while the 10-K of f has a 001- number (a delisting of one class only), in the lower / middle / upper float third of the cut | 113 / 190 / 379 | 116 / 198 / 374 | 133 / 218 / 358 | 148 / 216 / 352 | 140 / 239 / 338 | 141 / 255 / 368 | 155 / 227 / 387 |
| left: no filing list in the store (CIK in the exception file) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| points with an 8-A12B/A or a second 8-A12B on or before f | 1315 | 1325 | 1296 | 1294 | 1300 | 1305 | 1317 |
| points where an 8-A12B and a 25, 25-NSE or 15-12B have the same filing date as the latest listing form on or before f (the tie that the order of the file decides; the rule is not changed) | 101 | 100 | 103 | 116 | 118 | 113 | 106 |
| points whose cut from t1 (year of t1 minus 1) differs from the cut of f (year of f minus 1) | 786 | 651 | 587 | 571 | 525 | 475 | 430 |
| self-check of the 001- convention (a count, it decides nothing): points with no listing form on or before f and an exchange of today in NYSE / Nasdaq / NYSE American; of these, with a 001- number | 781; 191 | 768; 194 | 744; 191 | 729; 202 | 693; 201 | 654; 207 | 625; 198 |
| old rule (undated), for comparison: left (a) no listing sign (a ticker folder, an exchange now, or a listing form of any date) | 1418 | 1166 | 971 | 825 | 792 | 736 | 654 |
| old rule (undated), for comparison: listing evidence dated on or before f | 3125 | 3029 | 2913 | 2827 | 2818 | 2849 | 2794 |
| old rule (undated), for comparison: listed now only (no listing form by f) | 756 | 744 | 721 | 705 | 670 | 631 | 604 |
| old rule (undated), for comparison: an 8-A12B after f only | 104 | 69 | 56 | 44 | 33 | 18 | 11 |
| old rule (undated), for comparison: a Form 25 or 15-12B after f only | 384 | 306 | 253 | 205 | 174 | 138 | 110 |
| left: (a) not listed at f (the dated listing rule: the three rows above) | 2420 | 2065 | 1791 | 1578 | 1476 | 1330 | 1224 |
| left: no facts file in the store | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: facts with no us-gaap part | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: no 10-K observation at f (amendment, or filing lag outside 0 to 400 days) | 56 | 43 | 37 | 28 | 42 | 31 | 18 |
| left: (b) class bank | 266 | 256 | 248 | 232 | 231 | 228 | 222 |
| left: (b) class insurer | 85 | 80 | 73 | 71 | 73 | 70 | 68 |
| left: (b) class utility | 88 | 81 | 75 | 71 | 72 | 70 | 69 |
| left: (b) class real estate | 184 | 177 | 174 | 173 | 177 | 164 | 156 |
| left: (b) class fund | 17 | 15 | 25 | 25 | 11 | 9 | 27 |
| left: (b) class other | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: (c) the model refuses the company | 1266 | 1219 | 1134 | 1098 | 1079 | 1131 | 1092 |
| &nbsp;&nbsp;of which: history too short | 381 | 348 | 282 | 238 | 254 | 270 | 244 |
| &nbsp;&nbsp;of which: missing capex | 74 | 82 | 77 | 90 | 113 | 116 | 124 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents | 1 | 0 | 0 | 0 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing capex+shares_diluted | 12 | 18 | 13 | 8 | 10 | 10 | 5 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents | 11 | 9 | 6 | 2 | 4 | 0 | 1 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents+shares_diluted | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow | 1 | 1 | 0 | 2 | 1 | 1 | 2 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex | 2 | 1 | 1 | 1 | 1 | 2 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents | 0 | 3 | 1 | 1 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+shares_diluted | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: missing shares_diluted | 102 | 104 | 113 | 112 | 97 | 55 | 42 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: no convergence | 0 | 0 | 0 | 1 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: the model equity is not positive | 681 | 652 | 641 | 643 | 599 | 675 | 674 |
| left: (c) the model value is not above 0 | 41 | 49 | 26 | 19 | 31 | 36 | 38 |
| left: (d) no share count for the float date | 35 | 28 | 26 | 20 | 25 | 20 | 10 |
| left: (d) scale flag (float_huge, float_units or price_range) | 4 | 5 | 11 | 7 | 7 | 12 | 13 |
| left: (d) scale flag price_jump only | 10 | 6 | 4 | 9 | 8 | 11 | 7 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 170 / 381 / 130 | 196 / 333 / 123 | 204 / 326 / 111 | 221 / 298 / 125 | 208 / 249 / 142 | 221 / 294 / 160 | 282 / 264 / 128 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| equity-weight refusals as a share of the candidates | 11.8 % (681 of 5787) | 12.3 % (652 of 5314) | 13.0 % (641 of 4914) | 14.0 % (644 of 4606) | 13.3 % (599 of 4487) | 15.4 % (675 of 4372) | 16.2 % (674 of 4173) |
| check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0 | - | - | - | - | - | - | - |
| check: the 2012 table: refused for the equity weight again | - | - | - | - | - | - | - |
| check: the 2012 table: refused for another reason | - | - | - | - | - | - | - |
| with a model (rules a to c) | 1364 | 1329 | 1331 | 1311 | 1295 | 1303 | 1259 |
| with a proxy (all four rules) | 1315 | 1290 | 1290 | 1275 | 1255 | 1260 | 1229 |
| in the two upper float thirds | 877 | 860 | 860 | 850 | 837 | 840 | 820 |

Floor line: not applied (seen start years; the size floor is a rule of the blind table).

Limits:
- Most companies that were listed before electronic filing (about 1996), many of them old and large NYSE and Nasdaq companies, have no 8-A12B on EDGAR; under the form branch they are out whether they later died or survived, and the 001- branch keeps only those whose 10-K has a 001- file number. The blind table is therefore not a test of the companies that the rule drops. This is a limit of scope, not a bias.
- The filing list gives the form type only, not the class of the security: any 8-A12B counts, and a 25, 25-NSE or 15-12B ends the listing whatever its class. Two forms of one date keep the order of the file.
- The filing lists hold every page of the SEC list of each candidate (back to 1994). A listing form filed before EDGAR (about 1996) is not in them; such a company is decided by the 001- branch.
- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines "of which" say which companies the model removes, by the reason of its refusal.
- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.

## Equity-weight refusals among the candidates, for each seen start year

| start year | candidates | equity-weight refusals (lower / middle / upper float third) | share of the candidates |
|---|---|---|---|
| 2017 | 5787 | 681 (170 / 381 / 130) | 11.8% |
| 2018 | 5314 | 652 (196 / 333 / 123) | 12.3% |
| 2019 | 4914 | 641 (204 / 326 / 111) | 13.0% |
| 2020 | 4606 | 644 (221 / 298 / 125) | 14.0% |
| 2021 | 4487 | 599 (208 / 249 / 142) | 13.3% |
| 2022 | 4372 | 675 (221 / 294 / 160) | 15.4% |
| 2023 | 4173 | 674 (282 / 264 / 128) | 16.2% |

The blind years 2011 to 2015 (`analysis/priors/v6_counts_2026-12-03.md`): 2.3% in 2012 up to 13.1% in 2015.

## Rank persistence on the harness points (seen start years 2017 to 2023; returns of seen years)

Population: the points that pass the universe rule (listing, standard template, a model at f, a clean proxy at t0) and lie in the two upper float thirds of their cut (design 3b item 6, step 2). Statistic as `fa dcf float-proxy persistence`: the 1-year proxy return t1 to t2 (a later float date within 365 +- 45 days; a split-flagged point is left out), the excess over the equal weight of the start month (a month with fewer than 30 points takes its calendar quarter; the groups are made inside the points of the list), the Spearman between adjacent start years for the same companies, the mean over the pairs.

points by start year (stay after the universe rule / in the two upper thirds / of them with a return t1 to t2): 2017: 1315 / 877 / 766, 2018: 1290 / 860 / 732, 2019: 1290 / 860 / 752, 2020: 1275 / 850 / 775, 2021: 1255 / 837 / 754, 2022: 1260 / 840 / 762, 2023: 1229 / 820 / 750
split-flagged points left out (selected points): 33

Floor points (the selected points) by the 1-year return of the read (`wf_v6::return_of`; counts only, no return value is printed):

| start year | floor points | 1-year proxy return | exit return (no later float row: the read gives it an amendment 3 bound) | split flagged | missing | usable for the read (return or exit, no split) | share usable / floor points |
|---|---|---|---|---|---|---|---|
| 2017 | 877 | 766 | 36 | 4 | 71 | 802 | 0.9145 |
| 2018 | 860 | 732 | 42 | 4 | 82 | 774 | 0.9000 |
| 2019 | 860 | 752 | 29 | 6 | 73 | 781 | 0.9081 |
| 2020 | 850 | 775 | 22 | 4 | 49 | 797 | 0.9376 |
| 2021 | 837 | 754 | 21 | 4 | 58 | 775 | 0.9259 |
| 2022 | 840 | 762 | 20 | 5 | 53 | 782 | 0.9310 |
| 2023 | 820 | 750 | 20 | 6 | 44 | 770 | 0.9390 |

The lowest share over the seen start years: 0.9000 (start year 2018); floor(lowest share x 1282) = 1153.

| pair | n (two upper thirds) | Spearman (two upper thirds) | n (all that stay) | Spearman (all that stay) |
|---|---|---|---|---|
| 2017-2018 | 651 | 0.074 | 953 | 0.039 |
| 2018-2019 | 639 | 0.193 | 915 | 0.156 |
| 2019-2020 | 662 | -0.335 | 931 | 0.372 |
| 2020-2021 | 654 | -0.147 | 933 | -0.393 |
| 2021-2022 | 654 | -0.037 | 925 | -0.057 |
| 2022-2023 | 662 | 0.222 | 957 | 0.062 |
| mean of the pairs | (6 pairs) | -0.005 | (6 pairs) | 0.030 |
| standard deviation of the pairs (n - 1) | | 0.213 | | 0.253 |
| comparison: all companies of the store (`fa dcf float-proxy persistence`, 2017 to 2023) | | 0.152 | | |

Negative pairs, two upper thirds: 2019-2020 (-0.335), 2020-2021 (-0.147), 2021-2022 (-0.037). Negative pairs, all that stay: 2020-2021 (-0.393), 2021-2022 (-0.057).

Groups: two upper thirds: 27 month groups kept (4539 points), 57 small month groups (752 points) in 28 quarter groups. All that stay: 38 month groups kept (6999 points), 46 small month groups (640 points) in 27 quarter groups.

Diagnostics of the difference between the two populations (they decide nothing). A: the companies of the two upper thirds with the excess of the groups of all that stay (the same population, the other groups). B: the points of the two upper thirds in the month groups with at least 30 points only (no quarter group).

| pair | n (A) | Spearman (A) | n (B) | Spearman (B) |
|---|---|---|---|---|
| 2017-2018 | 651 | 0.087 | 539 | 0.058 |
| 2018-2019 | 639 | 0.181 | 529 | 0.212 |
| 2019-2020 | 662 | 0.354 | 562 | -0.315 |
| 2020-2021 | 654 | -0.440 | 553 | -0.175 |
| 2021-2022 | 654 | -0.049 | 528 | -0.036 |
| 2022-2023 | 662 | 0.070 | 536 | 0.246 |
| mean of the pairs | | 0.034 (sd 0.268) | | -0.001 (sd 0.219) |
