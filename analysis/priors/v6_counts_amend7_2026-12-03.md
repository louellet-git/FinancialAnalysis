Status: NOT VALIDATED (Quality and Risk, amendment 7 item 3, step 2). The blind counts under rule 1 of amendment 7. Counts only: no return, no value statistic and no rank statistic of a blind year is computed. Run 2026-12-03 19:35:07 UTC, 322 s, code c34151b, store fa-data 82d5140. The page before rule 1 is `v6_counts_final_2026-12-03.md` (it stays as the record of that rule).
Command: `fa dcf walkforward --version6 --counts-only --cache <store> --cuts-file analysis/priors/v6_cut_ciks_2026-12-02.csv`.

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are blind: this page has counts only. The code computes no price move, no signal statistic and no rank statistic.
The check "the 2012 table": the cut of the points of start year 2012 (year of f minus 1) is cut 2009: 4 points, cut 2010: 450 points, cut 2011: 5624 points, cut 2012: 11 points, cut 2013: 8 points, cut 2014: 2 points. The 2012 table is the table of cut 2011. The check runs for the start years 2013 to 2015 only.
Candidate list: `analysis/priors/v6_cut_ciks_2026-12-02.csv`, 28348 rows, 27633 points after the first-f rule, 9030 CIKs, 1309 survivors in the store.
Store commit: 82d5140e24c2c4d6ef01d6474103dff283c65394. Code commit: c34151b2a1c4186a9170e649dc3a3c13a0ba94f4.
Run time: 322 s.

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
