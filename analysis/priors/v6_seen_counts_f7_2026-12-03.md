Status: NOT VALIDATED (sent to Quality and Risk 2026-12-03). The run used the frozen rule of commit 75476b1 (finding F7); the code commit line below shows its parent 9724e47, because the rule file was not yet committed when the run started. The source file was identical to the frozen copy, and the binary is newer than the file.

# Version 6 float table: counts only
Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md` (version 6, the fourth change after a seen result). The start years are SEEN years (design 3b item 3: the years 2017 to 2026 were seen), not blind. The size floor is a rule of the blind table and is not applied here.
The check "the 2012 table" did not run: no point of start year 2012.
Candidate list: `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, 34362 rows, 33653 points after the first-f rule, 6570 CIKs, 1767 survivors in the store.
Store commit: 54967b1b6f953c374c187b0bc16ae985c52d3b82. Code commit: 75476b11e6de9a4be70430de2cfe1e9e5b3a257d.
Run time: 735 s.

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
| left: (d) scale flag price_jump only | 17 | 16 | 5 | 14 | 10 | 13 | 6 |
| equity-weight refusals in the lower / middle / upper float third of the cut | 224 / 451 / 154 | 264 / 379 / 143 | 271 / 366 / 125 | 268 / 324 / 135 | 251 / 269 / 159 | 249 / 297 / 175 | 302 / 285 / 140 |
| equity-weight refusals that give a value with the price one third higher (a check, it decides nothing) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| equity-weight refusals as a share of the candidates | 14.3 % (829 of 5787) | 14.8 % (786 of 5314) | 15.5 % (762 of 4914) | 15.8 % (727 of 4606) | 15.1 % (679 of 4487) | 16.5 % (721 of 4372) | 17.4 % (727 of 4173) |
| check: the 2012 table (the equity-weight refusals run again with the parameter table that start year 2012 uses; a count, it decides nothing): give a value, or a value not above 0 | - | - | - | - | - | - | - |
| check: the 2012 table: refused for the equity weight again | - | - | - | - | - | - | - |
| check: the 2012 table: refused for another reason | - | - | - | - | - | - | - |
| with a model (rules a to c) | 1742 | 1680 | 1660 | 1636 | 1592 | 1578 | 1502 |
| with a proxy (all four rules) | 1688 | 1627 | 1613 | 1592 | 1548 | 1526 | 1464 |
| in the two upper float thirds | 1126 | 1085 | 1076 | 1062 | 1032 | 1018 | 976 |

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
