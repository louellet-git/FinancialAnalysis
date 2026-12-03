Status: NOT VALIDATED (Quality and Risk, amendment 7 item 3, the N run). Binary: code commit c34151b2a1c4186a9170e649dc3a3c13a0ba94f4 (release build; wf_power unchanged since 52973bf), sha256 686bbe3a326eec8e64ad86a2736bcc6dc430f49a7534067bc97bba0ca3d5c9f7. Panel seeds 1 to 10, `--seed` 0 (panel k uses (k - 1) x 10000); bootstrap 1,000 resamples, seed 7. Run: 2026-12-03 20:09:02 to 20:10:05 UTC, 62 s (wall), 4 min CPU on 4 cores. The `--out` path in the command line below was a scratch file.
Inputs: n = 790 = floor(878 x 0.9000) (design blob 40a5800, PR 472); rank persistence 0.05 (the cell: the seen persistence under rule 1 is -0.005, `v6_match_rank_persist_amend7_2026-12-03.md`). Presence 0.9785, factor share 0.049 and the three rival Spearman values are the seen measures under the old rule (as in `v6_match_rank_persist_2026-12-03.md`); the design measures again only the persistence and the usable share, so these inputs stay.
Result for the record: N = 5,000. No panel reaches "every se under 2%" on the grid, so each panel is "over 5,000" and amendment 2 sets N = 5,000 (the cost limit). At N = 5,000 the se/q is: V1 mean in-cut 1.5% to 1.9%, persistent 1.5% to 2.2% (above 2% in one or more panels); Newey-West t 2.5% to 3.4% and 2.6% to 3.6%; cluster t 2.2% to 3.3% and 2.2% to 3.4%.

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

# Search of the placebo count N (amendment 2, item 2)

Command: `fa dcf walkforward-power --panel-synth --names 790 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.05 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --placebo-n-search --panel-seeds 1..10 --out /tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/gb2/v6_power_nsearch_790.md`.

## Inputs

- Synthetic panels only, strength 0 (no signal), variant b noise (persistence 0.700); 790 names x 4 cuts, rank persistence 0.050; panel seeds [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]; the `--seed` of panel k is 0 + (k - 1) x 10000.
- For each panel: 5,000 in-cut and 5,000 persistent placebo runs (the persistent runs pooled over 10 signal draws, as in the power run); for each N of the grid (500, 1,000, 2,000, 3,000, 5,000) the FIRST N runs of each list (the prefix rule), the 95th percentile of each V1 form with a critical value (mean, Newey-West t, cluster t) and its bootstrap standard error (1000 resamples of the N values with replacement, seed 7, the percentile rule of `stat_row`).
- N of a panel: the smallest N of the grid at which the standard error of EVERY such percentile (in-cut and persistent, all V1 forms) is under 2% of the percentile; if none, "over 5,000" and N = 5,000 is used. N of the run: the largest N over the panels.
- The persistent list is interleaved: run r belongs to signal draw r mod 10, so the first N runs hold N / 10 runs of each of the 10 draws, as a run with `--placebo-runs N` does (the in-cut list has one draw at strength 0).

## Panel seed 1

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0288 (0.0023, 8.0%) | 0.0321 (0.0021, 6.7%) | 4.8075 (0.5721, 11.9%) | 5.3645 (0.4386, 8.2%) | 2.3106 (0.2485, 10.8%) | 2.3494 (0.1595, 6.8%) | no |
| 1,000 | 0.0312 (0.0012, 4.0%) | 0.0316 (0.0015, 4.6%) | 4.9481 (0.3620, 7.3%) | 4.8719 (0.3386, 7.0%) | 2.4771 (0.1779, 7.2%) | 2.3367 (0.1011, 4.3%) | no |
| 2,000 | 0.0313 (0.0009, 3.0%) | 0.0309 (0.0008, 2.5%) | 5.1006 (0.2249, 4.4%) | 5.0357 (0.2846, 5.7%) | 2.5151 (0.1212, 4.8%) | 2.3261 (0.0624, 2.7%) | no |
| 3,000 | 0.0303 (0.0007, 2.4%) | 0.0307 (0.0007, 2.2%) | 5.1299 (0.1888, 3.7%) | 4.9945 (0.2349, 4.7%) | 2.4752 (0.0987, 4.0%) | 2.3266 (0.0532, 2.3%) | no |
| 5,000 | 0.0303 (0.0006, 1.9%) | 0.0309 (0.0005, 1.7%) | 5.0636 (0.1531, 3.0%) | 4.8980 (0.1313, 2.7%) | 2.4515 (0.0794, 3.2%) | 2.2688 (0.0520, 2.3%) | no |

N of panel 1: over 5,000.

## Panel seed 2

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0308 (0.0017, 5.4%) | 0.0299 (0.0019, 6.4%) | 4.5549 (0.3199, 7.0%) | 4.5500 (0.3981, 8.7%) | 1.9515 (0.1325, 6.8%) | 2.1558 (0.1553, 7.2%) | no |
| 1,000 | 0.0301 (0.0011, 3.7%) | 0.0297 (0.0013, 4.3%) | 4.9110 (0.3051, 6.2%) | 4.5702 (0.2530, 5.5%) | 2.2893 (0.1376, 6.0%) | 2.2581 (0.1096, 4.9%) | no |
| 2,000 | 0.0294 (0.0009, 2.9%) | 0.0303 (0.0006, 2.1%) | 4.4826 (0.2549, 5.7%) | 4.4337 (0.1881, 4.2%) | 2.2807 (0.0941, 4.1%) | 2.2446 (0.0861, 3.8%) | no |
| 3,000 | 0.0294 (0.0008, 2.7%) | 0.0302 (0.0005, 1.8%) | 4.5374 (0.1890, 4.2%) | 4.6141 (0.1790, 3.9%) | 2.2892 (0.0774, 3.4%) | 2.2581 (0.0779, 3.5%) | no |
| 5,000 | 0.0293 (0.0005, 1.6%) | 0.0303 (0.0005, 1.7%) | 4.7592 (0.1641, 3.4%) | 4.5492 (0.1617, 3.6%) | 2.2896 (0.0510, 2.2%) | 2.2427 (0.0655, 2.9%) | no |

N of panel 2: over 5,000.

## Panel seed 3

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0304 (0.0014, 4.7%) | 0.0300 (0.0018, 6.1%) | 5.6547 (0.6886, 12.2%) | 5.1877 (0.4786, 9.2%) | 2.4884 (0.3638, 14.6%) | 2.0906 (0.1353, 6.5%) | no |
| 1,000 | 0.0309 (0.0012, 3.7%) | 0.0298 (0.0013, 4.2%) | 4.6805 (0.3686, 7.9%) | 5.0482 (0.3770, 7.5%) | 2.4121 (0.1442, 6.0%) | 1.9855 (0.1117, 5.6%) | no |
| 2,000 | 0.0292 (0.0009, 3.1%) | 0.0297 (0.0008, 2.6%) | 4.7050 (0.2128, 4.5%) | 4.6606 (0.2294, 4.9%) | 2.3037 (0.1053, 4.6%) | 1.9774 (0.0734, 3.7%) | no |
| 3,000 | 0.0284 (0.0006, 2.2%) | 0.0308 (0.0007, 2.3%) | 4.7000 (0.1676, 3.6%) | 5.0640 (0.1890, 3.7%) | 2.2928 (0.0772, 3.4%) | 2.1192 (0.0794, 3.7%) | no |
| 5,000 | 0.0291 (0.0004, 1.5%) | 0.0313 (0.0006, 2.0%) | 4.7091 (0.1369, 2.9%) | 5.2575 (0.1670, 3.2%) | 2.3156 (0.0531, 2.3%) | 2.1926 (0.0580, 2.6%) | no |

N of panel 3: over 5,000.

## Panel seed 4

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0262 (0.0015, 5.7%) | 0.0289 (0.0020, 7.0%) | 4.2078 (0.2901, 6.9%) | 4.6191 (0.3343, 7.2%) | 2.1611 (0.2048, 9.5%) | 2.0498 (0.1666, 8.1%) | no |
| 1,000 | 0.0277 (0.0011, 4.0%) | 0.0289 (0.0008, 2.9%) | 4.3724 (0.2856, 6.5%) | 4.5252 (0.2224, 4.9%) | 2.1555 (0.1545, 7.2%) | 2.1490 (0.1298, 6.0%) | no |
| 2,000 | 0.0288 (0.0006, 2.1%) | 0.0291 (0.0009, 3.1%) | 4.4721 (0.1944, 4.3%) | 4.3732 (0.1633, 3.7%) | 2.1963 (0.0995, 4.5%) | 2.0412 (0.0954, 4.7%) | no |
| 3,000 | 0.0286 (0.0005, 1.7%) | 0.0294 (0.0008, 2.7%) | 4.4721 (0.1663, 3.7%) | 4.3880 (0.1396, 3.2%) | 2.3043 (0.0798, 3.5%) | 2.0287 (0.0826, 4.1%) | no |
| 5,000 | 0.0288 (0.0004, 1.5%) | 0.0308 (0.0007, 2.2%) | 4.5776 (0.1128, 2.5%) | 4.6686 (0.1204, 2.6%) | 2.3023 (0.0574, 2.5%) | 2.1445 (0.0735, 3.4%) | no |

N of panel 4: over 5,000.

## Panel seed 5

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0296 (0.0021, 7.0%) | 0.0278 (0.0019, 6.8%) | 4.1324 (0.4278, 10.4%) | 4.5389 (0.4648, 10.2%) | 2.1658 (0.3005, 13.9%) | 2.1898 (0.1880, 8.6%) | no |
| 1,000 | 0.0294 (0.0012, 3.9%) | 0.0278 (0.0011, 3.9%) | 5.0019 (0.4283, 8.6%) | 4.6660 (0.3235, 6.9%) | 2.5203 (0.1586, 6.3%) | 2.1332 (0.1370, 6.4%) | no |
| 2,000 | 0.0294 (0.0008, 2.6%) | 0.0291 (0.0010, 3.3%) | 4.7305 (0.2914, 6.2%) | 4.7768 (0.2238, 4.7%) | 2.3973 (0.0878, 3.7%) | 2.2065 (0.0839, 3.8%) | no |
| 3,000 | 0.0291 (0.0006, 2.0%) | 0.0300 (0.0008, 2.6%) | 4.6776 (0.2144, 4.6%) | 4.8309 (0.1974, 4.1%) | 2.3818 (0.0701, 2.9%) | 2.2751 (0.0823, 3.6%) | no |
| 5,000 | 0.0292 (0.0005, 1.7%) | 0.0303 (0.0006, 2.0%) | 4.7985 (0.1369, 2.9%) | 4.8212 (0.1520, 3.2%) | 2.4077 (0.0622, 2.6%) | 2.2840 (0.0675, 3.0%) | no |

N of panel 5: over 5,000.

## Panel seed 6

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0308 (0.0020, 6.6%) | 0.0311 (0.0015, 5.0%) | 4.8915 (0.6424, 13.1%) | 4.7836 (0.3943, 8.2%) | 2.3980 (0.2695, 11.2%) | 2.2664 (0.1593, 7.0%) | no |
| 1,000 | 0.0298 (0.0014, 4.6%) | 0.0322 (0.0013, 3.9%) | 4.8405 (0.3882, 8.0%) | 4.9038 (0.3255, 6.6%) | 2.3934 (0.2116, 8.8%) | 2.2838 (0.1079, 4.7%) | no |
| 2,000 | 0.0289 (0.0008, 2.6%) | 0.0306 (0.0007, 2.4%) | 4.5466 (0.2573, 5.7%) | 4.6714 (0.1584, 3.4%) | 2.1322 (0.1569, 7.4%) | 2.2086 (0.0686, 3.1%) | no |
| 3,000 | 0.0291 (0.0006, 2.1%) | 0.0312 (0.0006, 2.0%) | 4.5458 (0.1683, 3.7%) | 4.7797 (0.1438, 3.0%) | 2.1840 (0.0916, 4.2%) | 2.2655 (0.0682, 3.0%) | no |
| 5,000 | 0.0290 (0.0005, 1.7%) | 0.0312 (0.0005, 1.5%) | 4.5669 (0.1511, 3.3%) | 4.8997 (0.1395, 2.8%) | 2.2316 (0.0668, 3.0%) | 2.3235 (0.0541, 2.3%) | no |

N of panel 6: over 5,000.

## Panel seed 7

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0279 (0.0017, 6.2%) | 0.0292 (0.0016, 5.4%) | 4.0750 (0.4402, 10.8%) | 4.0196 (0.3575, 8.9%) | 2.0243 (0.1773, 8.8%) | 2.1881 (0.1603, 7.3%) | no |
| 1,000 | 0.0288 (0.0011, 3.9%) | 0.0298 (0.0017, 5.8%) | 4.1257 (0.3215, 7.8%) | 4.5225 (0.3444, 7.6%) | 2.0244 (0.1243, 6.1%) | 2.2553 (0.1277, 5.7%) | no |
| 2,000 | 0.0301 (0.0008, 2.8%) | 0.0301 (0.0012, 3.8%) | 4.2851 (0.2361, 5.5%) | 4.5413 (0.2507, 5.5%) | 2.1412 (0.1159, 5.4%) | 2.2297 (0.0969, 4.3%) | no |
| 3,000 | 0.0297 (0.0007, 2.4%) | 0.0303 (0.0008, 2.7%) | 4.4062 (0.1895, 4.3%) | 4.5627 (0.1941, 4.3%) | 2.2004 (0.0841, 3.8%) | 2.2272 (0.0775, 3.5%) | no |
| 5,000 | 0.0295 (0.0005, 1.6%) | 0.0301 (0.0006, 1.9%) | 4.4619 (0.1490, 3.3%) | 4.6319 (0.1229, 2.7%) | 2.2346 (0.0644, 2.9%) | 2.3262 (0.0637, 2.7%) | no |

N of panel 7: over 5,000.

## Panel seed 8

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0289 (0.0013, 4.5%) | 0.0333 (0.0020, 6.0%) | 4.5737 (0.4822, 10.5%) | 5.0103 (0.6253, 12.5%) | 2.2194 (0.1789, 8.1%) | 2.2229 (0.1346, 6.1%) | no |
| 1,000 | 0.0292 (0.0012, 4.1%) | 0.0324 (0.0012, 3.7%) | 4.6661 (0.3918, 8.4%) | 4.8189 (0.3092, 6.4%) | 2.3134 (0.1637, 7.1%) | 2.0829 (0.0786, 3.8%) | no |
| 2,000 | 0.0302 (0.0008, 2.6%) | 0.0318 (0.0010, 3.1%) | 4.7675 (0.2169, 4.5%) | 4.8928 (0.2601, 5.3%) | 2.3806 (0.1142, 4.8%) | 2.0829 (0.0615, 3.0%) | no |
| 3,000 | 0.0300 (0.0007, 2.3%) | 0.0315 (0.0008, 2.5%) | 4.9625 (0.2150, 4.3%) | 4.8591 (0.2026, 4.2%) | 2.3921 (0.0838, 3.5%) | 2.0775 (0.0510, 2.5%) | no |
| 5,000 | 0.0299 (0.0005, 1.6%) | 0.0309 (0.0006, 2.0%) | 4.6975 (0.1559, 3.3%) | 4.7432 (0.1358, 2.9%) | 2.3751 (0.0655, 2.8%) | 2.0636 (0.0458, 2.2%) | no |

N of panel 8: over 5,000.

## Panel seed 9

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0298 (0.0019, 6.4%) | 0.0300 (0.0019, 6.3%) | 5.0525 (0.3171, 6.3%) | 4.3103 (0.4932, 11.4%) | 2.5684 (0.2199, 8.6%) | 2.2825 (0.2630, 11.5%) | no |
| 1,000 | 0.0277 (0.0012, 4.3%) | 0.0315 (0.0009, 3.0%) | 4.3227 (0.3217, 7.4%) | 4.7637 (0.3549, 7.5%) | 2.1883 (0.1671, 7.6%) | 2.4559 (0.1901, 7.7%) | no |
| 2,000 | 0.0289 (0.0010, 3.3%) | 0.0305 (0.0007, 2.3%) | 4.3505 (0.2250, 5.2%) | 4.9128 (0.2731, 5.6%) | 2.3625 (0.1278, 5.4%) | 2.4820 (0.1183, 4.8%) | no |
| 3,000 | 0.0282 (0.0007, 2.5%) | 0.0305 (0.0006, 1.8%) | 4.4184 (0.1452, 3.3%) | 4.9609 (0.1828, 3.7%) | 2.3139 (0.0927, 4.0%) | 2.4351 (0.0838, 3.4%) | no |
| 5,000 | 0.0278 (0.0005, 1.7%) | 0.0306 (0.0005, 1.5%) | 4.4111 (0.1322, 3.0%) | 4.8699 (0.1327, 2.7%) | 2.3157 (0.0740, 3.2%) | 2.3485 (0.0731, 3.1%) | no |

N of panel 9: over 5,000.

## Panel seed 10

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0279 (0.0012, 4.2%) | 0.0277 (0.0014, 5.1%) | 3.8755 (0.5483, 14.1%) | 4.3522 (0.4467, 10.3%) | 1.9966 (0.1865, 9.3%) | 2.0839 (0.2480, 11.9%) | no |
| 1,000 | 0.0278 (0.0011, 3.9%) | 0.0289 (0.0013, 4.4%) | 4.1732 (0.3578, 8.6%) | 4.3134 (0.3067, 7.1%) | 2.1461 (0.1213, 5.7%) | 2.0963 (0.1776, 8.5%) | no |
| 2,000 | 0.0288 (0.0007, 2.5%) | 0.0298 (0.0010, 3.3%) | 4.7394 (0.2108, 4.4%) | 4.4216 (0.2076, 4.7%) | 2.2930 (0.1024, 4.5%) | 2.0940 (0.0967, 4.6%) | no |
| 3,000 | 0.0284 (0.0007, 2.3%) | 0.0306 (0.0007, 2.3%) | 4.6121 (0.2001, 4.3%) | 4.6324 (0.1513, 3.3%) | 2.2366 (0.0907, 4.1%) | 2.2803 (0.0746, 3.3%) | no |
| 5,000 | 0.0282 (0.0004, 1.6%) | 0.0309 (0.0006, 1.8%) | 4.5997 (0.1414, 3.1%) | 4.7022 (0.1437, 3.1%) | 2.2452 (0.0731, 3.3%) | 2.2667 (0.0616, 2.7%) | no |

N of panel 10: over 5,000.

## Result

N = 5,000 (the largest N over the 10 panels); at least one panel needs over 5,000, N = 5,000 is the cost limit.

Total run time: 62 s.
