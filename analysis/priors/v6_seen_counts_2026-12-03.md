# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are SEEN years (design 3b item 3: the years 2017 to 2026 were seen), not blind. The size floor is a rule of the blind table and is not applied here.
Candidate list: `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, 34362 rows, 33653 points after the first-f rule, 6570 CIKs, 1767 survivors in the store.
Store commit: 54967b1b6f953c374c187b0bc16ae985c52d3b82. Code commit: b8c3d76a43cf002502d208db00c1ef073cf5f7a6.
Run time: 995 s.

The universe rule. A point leaves at the first rule that it fails, in this order:
- (a) a listing sign: a ticker folder in the store (a ticker now), an exchange in the filing list now, or a Form 8-A12B, 25, 25-NSE or 15-12B in the filing list. Then the facts: a facts file with a us-gaap part, and a 10-K observation at f.
- (b) the standard template (the class rules of the automatic model): a bank, an insurer, a utility, a real estate company, a fund or another class leaves.
- (c) a model at f: the facts filed by f, the table of the year before f, the model of the automatic path.
- (d) a proxy at t0 (the float date printed in the 10-K of f) that passes the scale filter of A-205.
- The two upper float thirds: the points with a proxy, sorted by the float at t0, without the first n / 3 (integer division).

| line | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 |
|---|---|---|---|---|---|---|---|
| candidates (one point for each CIK) | 5787 | 5314 | 4914 | 4606 | 4487 | 4372 | 4173 |
| left: (a) no listing sign | 1659 | 1382 | 1161 | 1003 | 957 | 890 | 831 |
| left: no facts file in the store | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: facts with no us-gaap part | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: no 10-K observation at f (amendment, or filing lag outside 0 to 400 days) | 62 | 43 | 36 | 28 | 42 | 27 | 15 |
| left: (b) class bank | 436 | 408 | 390 | 360 | 353 | 340 | 333 |
| left: (b) class insurer | 97 | 92 | 82 | 79 | 80 | 76 | 72 |
| left: (b) class utility | 86 | 78 | 72 | 69 | 71 | 67 | 66 |
| left: (b) class real estate | 185 | 181 | 175 | 176 | 176 | 160 | 152 |
| left: (b) class fund | 16 | 15 | 24 | 24 | 11 | 9 | 20 |
| left: (b) class other | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| left: (c) the model refuses the company | 1455 | 1387 | 1280 | 1209 | 1173 | 1184 | 1143 |
| &nbsp;&nbsp;of which: history too short | 389 | 357 | 290 | 244 | 247 | 266 | 236 |
| &nbsp;&nbsp;of which: missing capex | 92 | 92 | 86 | 102 | 127 | 121 | 125 |
| &nbsp;&nbsp;of which: missing capex+cash_and_equivalents | 2 | 0 | 0 | 0 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing capex+shares_diluted | 13 | 18 | 14 | 10 | 10 | 10 | 5 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents | 13 | 13 | 9 | 4 | 5 | 2 | 3 |
| &nbsp;&nbsp;of which: missing cash_and_equivalents+shares_diluted | 2 | 0 | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow | 2 | 1 | 1 | 2 | 1 | 1 | 2 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex | 3 | 1 | 1 | 2 | 2 | 2 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+cash_and_equivalents | 0 | 3 | 1 | 1 | 0 | 1 | 0 |
| &nbsp;&nbsp;of which: missing operating_cash_flow+capex+shares_diluted | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| &nbsp;&nbsp;of which: missing shares_diluted | 110 | 115 | 116 | 117 | 102 | 59 | 45 |
| &nbsp;&nbsp;of which: no fixed point of the equity weight: the model equity is not positive | 829 | 786 | 762 | 727 | 679 | 721 | 727 |
| left: (c) the model value is not above 0 | 49 | 48 | 34 | 22 | 32 | 41 | 39 |
| left: (d) no share count for the float date | 32 | 28 | 26 | 20 | 24 | 19 | 11 |
| left: (d) scale flag (float_huge, float_units or price_range) | 5 | 9 | 16 | 10 | 10 | 20 | 21 |
| left: (d) scale flag price_jump only | 17 | 13 | 5 | 14 | 9 | 12 | 6 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 224 / 451 / 154 | 264 / 379 / 143 | 271 / 366 / 125 | 268 / 324 / 135 | 251 / 269 / 159 | 249 / 297 / 175 | 302 / 285 / 140 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| with a model (rules a to c) | 1742 | 1680 | 1660 | 1636 | 1592 | 1578 | 1502 |
| with a proxy (all four rules) | 1688 | 1630 | 1613 | 1592 | 1549 | 1527 | 1464 |
| in the two upper float thirds | 1126 | 1087 | 1076 | 1062 | 1033 | 1018 | 976 |

Floor line: not applied (seen start years; the size floor is a rule of the blind table).

Limits:
- A ticker folder of the store counts as a listing now; the exchange file of the SEC is not in the store, so a company that is on an exchange now and has no ticker folder is known by the exchange field of its filing list only.
- The filing lists hold the recent filings and the older pages of 2009 to 2020. A listing form before 2009 may be missing.
- The scale filter on the decision side reads only the rows filed on or before f (A-205 amendment, 2026-12-03): price_jump compares the proxy of t0 with the earlier float date only (its one-neighbour form). The rule (c) refusals are a selection: the lines "of which" say which companies the model removes, by the reason of its refusal.
- The table of parameters of each cut is estimated from the facts filed by 31 December of the year before f, for all the companies of the candidate list that pass the listing rule and have facts.

## Equity-weight refusals among the candidates, for each seen start year

| start year | candidates | equity-weight refusals (lower / middle / upper float third) | share of the candidates |
|---|---|---|---|
| 2017 | 5787 | 829 (224 / 451 / 154) | 14.3% |
| 2018 | 5314 | 786 (264 / 379 / 143) | 14.8% |
| 2019 | 4914 | 762 (271 / 366 / 125) | 15.5% |
| 2020 | 4606 | 727 (268 / 324 / 135) | 15.8% |
| 2021 | 4487 | 679 (251 / 269 / 159) | 15.1% |
| 2022 | 4372 | 721 (249 / 297 / 175) | 16.5% |
| 2023 | 4173 | 727 (302 / 285 / 140) | 17.4% |

The blind years 2011 to 2015 (`analysis/priors/v6_counts_2026-12-03.md`): 2.3% in 2012 up to 13.1% in 2015.

## Rank persistence on the harness points (seen start years 2017 to 2023; returns of seen years)

Population: the points that pass the universe rule (listing, standard template, a model at f, a clean proxy at t0) and lie in the two upper float thirds of their cut (design 3b item 6, step 2). Statistic as `fa dcf float-proxy persistence`: the 1-year proxy return t1 to t2 (a later float date within 365 +- 45 days; a split-flagged point is left out), the excess over the equal weight of the start month (a month with fewer than 30 points takes its calendar quarter; the groups are made inside the points of the list), the Spearman between adjacent start years for the same companies, the mean over the pairs.

points by start year (stay after the universe rule / in the two upper thirds / of them with a return t1 to t2): 2017: 1688 / 1126 / 981, 2018: 1630 / 1087 / 935, 2019: 1613 / 1076 / 946, 2020: 1592 / 1062 / 960, 2021: 1549 / 1033 / 929, 2022: 1527 / 1018 / 925, 2023: 1464 / 976 / 892
split-flagged points left out (selected points): 50

| pair | n (two upper thirds) | Spearman (two upper thirds) | n (all that stay) | Spearman (all that stay) |
|---|---|---|---|---|
| 2017-2018 | 835 | 0.037 | 1233 | 0.070 |
| 2018-2019 | 823 | 0.157 | 1186 | 0.182 |
| 2019-2020 | 831 | -0.199 | 1189 | 0.203 |
| 2020-2021 | 812 | 0.209 | 1179 | -0.135 |
| 2021-2022 | 810 | -0.022 | 1153 | -0.061 |
| 2022-2023 | 802 | 0.201 | 1157 | 0.091 |
| mean of the pairs | (6 pairs) | 0.064 | (6 pairs) | 0.058 |
| standard deviation of the pairs (n - 1) | | 0.159 | | 0.133 |
| comparison: all companies of the store (`fa dcf float-proxy persistence`, 2017 to 2023) | | 0.152 | | |

Negative pairs, two upper thirds: 2019-2020 (-0.199), 2021-2022 (-0.022). Negative pairs, all that stay: 2020-2021 (-0.135), 2021-2022 (-0.061).

Groups: two upper thirds: 38 month groups kept (5939 points), 46 small month groups (629 points) in 27 quarter groups. All that stay: 41 month groups kept (8751 points), 43 small month groups (773 points) in 26 quarter groups.

Diagnostics of the difference between the two populations (they decide nothing). A: the companies of the two upper thirds with the excess of the groups of all that stay (the same population, the other groups). B: the points of the two upper thirds in the month groups with at least 30 points only (no quarter group).

| pair | n (A) | Spearman (A) | n (B) | Spearman (B) |
|---|---|---|---|---|
| 2017-2018 | 835 | 0.105 | 742 | 0.018 |
| 2018-2019 | 823 | 0.208 | 727 | 0.158 |
| 2019-2020 | 831 | 0.210 | 723 | -0.222 |
| 2020-2021 | 812 | -0.149 | 716 | 0.188 |
| 2021-2022 | 810 | -0.064 | 741 | -0.006 |
| 2022-2023 | 802 | 0.090 | 709 | 0.220 |
| mean of the pairs | | 0.067 (sd 0.146) | | 0.059 (sd 0.166) |

## Reading (findings F2 and F5a of Quality and Risk)

- F2. The rank persistence on the decision population (the harness points of the seen start years, two upper float thirds) is 0.064 (6 pairs, standard deviation 0.159). It is lower than 0.152, the value of all companies of the store. The match of this value gives the input 0.0612 (`analysis/priors/v6_match_rank_persist_2026-12-03.md`, branch `claude/v6-match-persist`), so the 0.3 cell applies.
- The pairs 2019-2020 and 2020-2021 change sign between the two populations. Diagnostic A shows the cause: the same companies with the month groups of all that stay give the signs of all that stay. Thus the group means, not the companies, change the sign. The pairs that contain the year 2020 depend on the month groups. The mean of the pairs is 0.058 to 0.067 in all four forms.
- F5a. The equity-weight refusals are 14.3% to 17.4% of the candidates in the seen start years. This continues the rise of the blind years (2.3% in 2012 to 13.1% in 2015). The price check (a price one third higher) cures none of them in any year.

Limits:
- The index files of the SEC are not in the store. The seen candidates are the CIKs of the store (ticker folders and `_cik` folders; the `_cik` fetch covered the 10-K filers of 2010 to 2016). A company that filed its first 10-K after 2016 and then left is not in the list. The seen list thus has a bias toward survivors and early filers, and it is not the same kind of list as the blind list of 2011 to 2015 (index files). The comparison of the refusal shares is weaker for this reason.
- The return t1 to t2 reads all the float rows of the company, also the rows filed after f. This is the outcome side; the decision-side filter at f applies to the universe rule only.
- A company counts in a pair only if it is in the two upper thirds of both start years.
