Status: NOT VALIDATED (Quality and Risk gate G-A). The counts are the same as the earlier runs of this page (code d32f7ac, dff6933 and 52973bf, store 773b91e). This run adds one count row (G-A condition 4): the points where an 8-A12B and a 25-type form have the same filing date. The code commit 41d319c has the same code as 2a8acbf (41d319c adds only two documents).
Command: `fa dcf walkforward --version6 --counts-only --cache <store> --cuts-file analysis/priors/v6_cut_ciks_2026-12-02.csv`.

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are blind: this page has counts only. The code computes no price move, no signal statistic and no rank statistic.
The check "the 2012 table": the cut of the points of start year 2012 (year of f minus 1) is cut 2009: 4 points, cut 2010: 450 points, cut 2011: 5624 points, cut 2012: 11 points, cut 2013: 8 points, cut 2014: 2 points. The 2012 table is the table of cut 2011. The check runs for the start years 2013 to 2015 only.
Candidate list: `analysis/priors/v6_cut_ciks_2026-12-02.csv`, 28348 rows, 27633 points after the first-f rule, 9030 CIKs, 1309 survivors in the store.
Store commit: 773b91e2f39bcd17af930a7c7533537bcb3d730f. Code commit: 41d319c1de60edc407667c422d44fbb24bd56abb.
Run time: 152 s.

The universe rule. A point leaves at the first rule that it fails, in this order:
- (a) listed at f (amendments 5 and 6): of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f, the latest must be an 8-A12B (an 8-A12B/A is neither a start nor an end). With no such form, the 10-K of f must have a file number that starts 001-. No ticker folder and no exchange of today is read. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.
- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.
- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.
- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.
- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).

| line | 2011 | 2012 | 2013 | 2014 | 2015 |
|---|---|---|---|---|---|
| candidates (one point for each CIK) | 1349 | 6099 | 6746 | 6752 | 6687 |
| candidate CIKs with a filing list in the store | 1349 of 1349 | 6099 of 6099 | 6746 of 6746 | 6752 of 6752 | 6687 of 6687 |
| listed at f by the dated rule | 650 | 2112 | 2268 | 2400 | 2600 |
| &nbsp;&nbsp;of which: kept by the form branch (the latest of 8-A12B, 25, 25-NSE, 15-12B filed on or before f is an 8-A12B) | 513 | 1755 | 1896 | 2043 | 2227 |
| &nbsp;&nbsp;of which: kept by the 001- branch (no such form on or before f; the 10-K of f has a file number that starts 001-) | 137 | 357 | 372 | 357 | 373 |
| left: no listing form on or before f (and the 10-K of f has a 000- number, another one, or none) | 320 | 3081 | 3526 | 3391 | 3129 |
| &nbsp;&nbsp;of which: the 001- branch drops, in the lower / middle / upper float third of the cut | 164 / 78 / 78 | 1601 / 995 / 485 | 1832 / 1175 / 519 | 1827 / 1072 / 492 | 1773 / 923 / 433 |
| left: delisted at f (the latest listing form on or before f is a 25, 25-NSE or 15-12B) | 379 | 906 | 952 | 961 | 958 |
| &nbsp;&nbsp;of which: delisted at f by a Form 25 or 25-NSE (not a 15-12B) while the 10-K of f has a 001- number (a delisting of one class only), in the lower / middle / upper float third of the cut | 62 / 96 / 138 | 116 / 173 / 392 | 93 / 191 / 421 | 87 / 194 / 429 | 97 / 191 / 427 |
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
| left: (a) not listed at f (the dated listing rule: the three rows above) | 699 | 3987 | 4478 | 4352 | 4087 |
| left: no facts file in the store | 0 | 0 | 0 | 0 | 0 |
| left: facts with no us-gaap part | 0 | 0 | 0 | 0 | 0 |
| left: no 10-K observation at f (amendment, or filing lag outside 0 to 400 days) | 6 | 48 | 37 | 42 | 41 |
| left: (b) class bank | 42 | 170 | 192 | 190 | 215 |
| left: (b) class insurer | 21 | 45 | 47 | 51 | 55 |
| left: (b) class utility | 25 | 51 | 48 | 50 | 48 |
| left: (b) class real estate | 22 | 72 | 85 | 104 | 116 |
| left: (b) class fund | 3 | 10 | 12 | 15 | 14 |
| left: (b) class other | 0 | 0 | 0 | 0 | 0 |
| left: (c) the model refuses the company | 145 | 698 | 611 | 810 | 999 |
| &nbsp;&nbsp;of which: history too short | 33 | 440 | 280 | 280 | 340 |
| &nbsp;&nbsp;of which: missing capex | 14 | 38 | 59 | 59 | 74 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents | 0 | 0 | 2 | 0 | 0 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents+shares_diluted | 0 | 0 | 0 | 0 | 1 |
| &nbsp;&nbsp;of which: missing capex+shares_diluted | 0 | 7 | 2 | 2 | 3 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents | 4 | 5 | 5 | 10 | 9 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents+shares_diluted | 0 | 1 | 0 | 1 | 1 |
| &nbsp;&nbsp;of which: missing operating_cash_flow | 0 | 0 | 0 | 1 | 1 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex | 0 | 0 | 0 | 1 | 1 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents+shares_diluted | 0 | 0 | 0 | 0 | 2 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+shares_diluted | 0 | 0 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing shares_diluted | 10 | 45 | 43 | 61 | 70 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: no convergence | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: the model equity is not positive | 30 | 159 | 220 | 394 | 496 |
| &nbsp;&nbsp;of which: no table cell | 54 | 3 | 0 | 0 | 1 |
| left: (c) the model value is not above 0 | 4 | 10 | 26 | 8 | 20 |
| left: (d) no share count for the float date | 12 | 42 | 37 | 47 | 42 |
| left: (d) scale flag (float_huge, float_units or price_range) | 4 | 13 | 8 | 5 | 4 |
| left: (d) scale flag price_jump only | 0 | 3 | 6 | 9 | 5 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 18 / 5 / 7 | 9 / 104 / 46 | 12 / 118 / 90 | 40 / 249 / 105 | 53 / 326 / 117 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 |
| equity-weight refusals as a share of the candidates | 2.2 % (30 of 1349) | 2.6 % (159 of 6099) | 3.3 % (220 of 6746) | 5.8 % (394 of 6752) | 7.4 % (496 of 6687) |
| check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0 | - | - | 60 | 40 | 64 |
| check: the 2012 table: refused for the equity weight again | - | - | 160 | 354 | 432 |
| check: the 2012 table: refused for another reason | - | - | 0 | 0 | 0 |
| with a model (rules a to c) | 382 | 1008 | 1210 | 1130 | 1092 |
| with a proxy (all four rules) | 366 | 950 | 1159 | 1069 | 1041 |
| in the two upper float thirds | 244 | 634 | 773 | 713 | 694 |
| size floor (1282 names in each cut) | under the floor | under the floor | under the floor | under the floor | under the floor |

Floor line: under the size floor; it does not decide.

Limits:
- Most companies that were listed before electronic filing (about 1996), many of them old and large NYSE and Nasdaq companies, have no 8-A12B on EDGAR; under the form branch they are out whether they later died or survived, and the 001- branch keeps only those whose 10-K has a 001- file number. The blind table is therefore not a test of the companies that the rule drops. This is a limit of scope, not a bias.
- The filing list gives the form type only, not the class of the security: any 8-A12B counts, and a 25, 25-NSE or 15-12B ends the listing whatever its class. Two forms of one date keep the order of the file.
- The filing lists hold every page of the SEC list of each candidate (back to 1994). A listing form filed before EDGAR (about 1996) is not in them; such a company is decided by the 001- branch.
- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines "of which" say which companies the model removes, by the reason of its refusal.
- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.
