FLOAT PROXY: 1-year rank persistence of the excess returns, start years 2017 to 2023 (seen years; returns only)
store commit 54967b1b6f953c374c187b0bc16ae985c52d3b82; prices only where a ticker folder has prices.json
run time 85 s
companies 11273 (2082 ticker folders, the rest by CIK), with a proxy point 4619; split-flagged points left out 658
points: proxy 22767, close control 5752 (survivors with a price file)
month groups proxy: 61 kept (22198 points), 23 below 30 (569 points) using 21 quarter groups
month groups close: 24 kept (4996 points), 60 below 30 (756 points) using 28 quarter groups

points by start year: 2017: 3635 / 752, 2018: 3370 / 757, 2019: 3299 / 789, 2020: 3251 / 823, 2021: 3210 / 864, 2022: 3068 / 884, 2023: 2934 / 883

pair         n proxy   Spearman  n close   Spearman
2017-2018       3094      0.340      723     -0.007
2018-2019       2965      0.321      744      0.222
2019-2020       2923      0.278      776     -0.209
2020-2021       2862     -0.246      811     -0.181
2021-2022       2799     -0.220      854     -0.192
2022-2023       2732      0.438      872      0.140
mean             (6)      0.152      (6)     -0.038
