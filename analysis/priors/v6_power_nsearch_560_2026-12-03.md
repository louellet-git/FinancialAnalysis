Status: NOT VALIDATED (Quality and Risk gate G-B). Binary: code commit 52973bfaa6cedfa281b2c4f7315ad789f001f621 (release build). Panel seeds 1 to 10, `--seed` 0 (panel k uses (k - 1) x 10000); bootstrap 1,000 resamples, seed 7. Run: 2026-12-03 15:19:29 to 15:20:15 UTC, 46 s (wall), 2 min 46 s CPU on 4 cores. The `--out` path in the command line below was a scratch file; this page is that file with these status lines added.
Inputs: presence 0.9785, factor share 0.049 and the three rival Spearman values (0.0055, -0.0477, -0.0617) are the seen measures under the old rule (as in `v6_match_rank_persist_2026-12-03.md`); the design measures again only the persistence and the usable share, so these inputs stay.
Result for the record: N = 5,000. No panel reaches "every se under 2%" on the grid, so each panel is "over 5,000" and amendment 2 sets N = 5,000 (the cost limit). At N = 5,000 the se/q of the V1 mean is 1.5% to 2.4%, of the Newey-West t 2.4% to 3.6% and of the cluster t 2.3% to 3.6%.

A description of the power of the test, not a trial; no pass rule; not a variant; it does not change the record.

# Search of the placebo count N (amendment 2, item 2)

Command: `fa dcf walkforward-power --panel-synth --names 560 --cuts 4 --cuts-with-3y 4 --window-years 1 --cut-gap-years 1 --presence 0.9785 --factor-share 0.049 --rank-persist 0.05 --rival-rho-fcf 0.0055 --rival-rho-earn -0.0477 --rival-rho-book -0.0617 --placebo-n-search --panel-seeds 1..10 --out /tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/gb/v6_power_nsearch_560.md`.

## Inputs

- Synthetic panels only, strength 0 (no signal), variant b noise (persistence 0.700); 560 names x 4 cuts, rank persistence 0.050; panel seeds [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]; the `--seed` of panel k is 0 + (k - 1) x 10000.
- For each panel: 5,000 in-cut and 5,000 persistent placebo runs (the persistent runs pooled over 10 signal draws, as in the power run); for each N of the grid (500, 1,000, 2,000, 3,000, 5,000) the FIRST N runs of each list (the prefix rule), the 95th percentile of each V1 form with a critical value (mean, Newey-West t, cluster t) and its bootstrap standard error (1000 resamples of the N values with replacement, seed 7, the percentile rule of `stat_row`).
- N of a panel: the smallest N of the grid at which the standard error of EVERY such percentile (in-cut and persistent, all V1 forms) is under 2% of the percentile; if none, "over 5,000" and N = 5,000 is used. N of the run: the largest N over the panels.
- The persistent list is interleaved: run r belongs to signal draw r mod 10, so the first N runs hold N / 10 runs of each of the 10 draws, as a run with `--placebo-runs N` does (the in-cut list has one draw at strength 0).

## Panel seed 1

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0339 (0.0011, 3.3%) | 0.0352 (0.0028, 8.1%) | 4.7221 (0.4556, 9.6%) | 4.3447 (0.3891, 9.0%) | 2.3501 (0.2393, 10.2%) | 2.2096 (0.1480, 6.7%) | no |
| 1,000 | 0.0344 (0.0008, 2.4%) | 0.0360 (0.0016, 4.5%) | 4.6920 (0.3698, 7.9%) | 4.5893 (0.3301, 7.2%) | 2.2588 (0.1940, 8.6%) | 2.2023 (0.0989, 4.5%) | no |
| 2,000 | 0.0352 (0.0008, 2.1%) | 0.0387 (0.0013, 3.3%) | 4.6681 (0.2228, 4.8%) | 4.8992 (0.2771, 5.7%) | 2.3300 (0.1328, 5.7%) | 2.2816 (0.0830, 3.6%) | no |
| 3,000 | 0.0354 (0.0007, 1.9%) | 0.0385 (0.0011, 2.8%) | 4.6681 (0.1816, 3.9%) | 4.8713 (0.2064, 4.2%) | 2.3904 (0.0900, 3.8%) | 2.2659 (0.0710, 3.1%) | no |
| 5,000 | 0.0354 (0.0005, 1.5%) | 0.0386 (0.0007, 1.8%) | 4.6239 (0.1276, 2.8%) | 4.8813 (0.1670, 3.4%) | 2.3533 (0.0667, 2.8%) | 2.2764 (0.0590, 2.6%) | no |

N of panel 1: over 5,000.

## Panel seed 2

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0369 (0.0020, 5.3%) | 0.0379 (0.0022, 5.8%) | 5.3101 (0.3956, 7.4%) | 4.8358 (0.6536, 13.5%) | 2.5910 (0.1797, 6.9%) | 2.3945 (0.1664, 6.9%) | no |
| 1,000 | 0.0352 (0.0016, 4.5%) | 0.0377 (0.0020, 5.3%) | 4.6239 (0.3258, 7.0%) | 4.3485 (0.3362, 7.7%) | 2.3846 (0.1162, 4.9%) | 2.3616 (0.1616, 6.8%) | no |
| 2,000 | 0.0353 (0.0010, 2.7%) | 0.0382 (0.0011, 2.9%) | 4.6239 (0.2377, 5.1%) | 4.6384 (0.2441, 5.3%) | 2.2562 (0.1078, 4.8%) | 2.3613 (0.1035, 4.4%) | no |
| 3,000 | 0.0350 (0.0008, 2.3%) | 0.0383 (0.0009, 2.3%) | 4.5938 (0.1979, 4.3%) | 5.0205 (0.2510, 5.0%) | 2.2365 (0.1020, 4.6%) | 2.4137 (0.1007, 4.2%) | no |
| 5,000 | 0.0350 (0.0007, 2.1%) | 0.0382 (0.0007, 1.8%) | 4.4844 (0.1335, 3.0%) | 4.8907 (0.1755, 3.6%) | 2.2341 (0.0770, 3.4%) | 2.3428 (0.0638, 2.7%) | no |

N of panel 2: over 5,000.

## Panel seed 3

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0355 (0.0023, 6.3%) | 0.0375 (0.0022, 5.8%) | 4.7334 (0.4119, 8.7%) | 4.6773 (0.2956, 6.3%) | 2.5445 (0.2408, 9.5%) | 2.2383 (0.1324, 5.9%) | no |
| 1,000 | 0.0368 (0.0013, 3.6%) | 0.0384 (0.0015, 3.8%) | 4.8254 (0.2853, 5.9%) | 4.6980 (0.2321, 4.9%) | 2.4018 (0.1596, 6.6%) | 2.1545 (0.1369, 6.4%) | no |
| 2,000 | 0.0358 (0.0010, 2.7%) | 0.0367 (0.0012, 3.4%) | 4.8162 (0.1985, 4.1%) | 4.5677 (0.1845, 4.0%) | 2.3773 (0.1176, 4.9%) | 2.1184 (0.1050, 5.0%) | no |
| 3,000 | 0.0354 (0.0009, 2.4%) | 0.0368 (0.0010, 2.8%) | 4.9395 (0.1932, 3.9%) | 4.5656 (0.1724, 3.8%) | 2.4366 (0.0945, 3.9%) | 2.1662 (0.0868, 4.0%) | no |
| 5,000 | 0.0344 (0.0006, 1.8%) | 0.0374 (0.0009, 2.4%) | 4.7190 (0.1318, 2.8%) | 4.5757 (0.1568, 3.4%) | 2.3739 (0.0700, 2.9%) | 2.1692 (0.0667, 3.1%) | no |

N of panel 3: over 5,000.

## Panel seed 4

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0334 (0.0018, 5.4%) | 0.0361 (0.0015, 4.2%) | 4.5751 (0.4845, 10.6%) | 4.8205 (0.3877, 8.0%) | 1.9893 (0.2320, 11.7%) | 2.1235 (0.1594, 7.5%) | no |
| 1,000 | 0.0336 (0.0015, 4.5%) | 0.0352 (0.0014, 4.0%) | 4.5704 (0.3265, 7.1%) | 4.7687 (0.3298, 6.9%) | 2.2040 (0.1352, 6.1%) | 2.1235 (0.1275, 6.0%) | no |
| 2,000 | 0.0341 (0.0008, 2.4%) | 0.0368 (0.0011, 2.9%) | 4.6882 (0.2006, 4.3%) | 4.8482 (0.2173, 4.5%) | 2.2449 (0.0692, 3.1%) | 2.1394 (0.0877, 4.1%) | no |
| 3,000 | 0.0343 (0.0008, 2.3%) | 0.0383 (0.0008, 2.0%) | 4.6287 (0.1684, 3.6%) | 4.9116 (0.1669, 3.4%) | 2.2649 (0.0583, 2.6%) | 2.2072 (0.0884, 4.0%) | no |
| 5,000 | 0.0352 (0.0006, 1.7%) | 0.0386 (0.0007, 1.9%) | 4.7884 (0.1295, 2.7%) | 4.9116 (0.1395, 2.8%) | 2.3529 (0.0530, 2.3%) | 2.1904 (0.0585, 2.7%) | no |

N of panel 4: over 5,000.

## Panel seed 5

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0331 (0.0016, 4.7%) | 0.0314 (0.0021, 6.6%) | 3.9659 (0.3225, 8.1%) | 4.4497 (0.4782, 10.7%) | 2.1402 (0.2064, 9.6%) | 2.1047 (0.2190, 10.4%) | no |
| 1,000 | 0.0340 (0.0017, 4.9%) | 0.0329 (0.0013, 4.0%) | 4.6607 (0.2705, 5.8%) | 4.4349 (0.2770, 6.2%) | 2.2429 (0.1138, 5.1%) | 2.1580 (0.1006, 4.7%) | no |
| 2,000 | 0.0344 (0.0012, 3.4%) | 0.0335 (0.0010, 3.0%) | 4.8114 (0.2217, 4.6%) | 4.5149 (0.2037, 4.5%) | 2.2465 (0.0690, 3.1%) | 2.2159 (0.0836, 3.8%) | no |
| 3,000 | 0.0336 (0.0010, 3.0%) | 0.0345 (0.0008, 2.3%) | 4.7695 (0.1814, 3.8%) | 4.3450 (0.1963, 4.5%) | 2.2968 (0.0607, 2.6%) | 2.1947 (0.0688, 3.1%) | no |
| 5,000 | 0.0345 (0.0006, 1.7%) | 0.0339 (0.0006, 1.6%) | 4.8106 (0.1337, 2.8%) | 4.3274 (0.1574, 3.6%) | 2.3601 (0.0582, 2.5%) | 2.2058 (0.0608, 2.8%) | no |

N of panel 5: over 5,000.

## Panel seed 6

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0318 (0.0018, 5.7%) | 0.0371 (0.0013, 3.5%) | 4.0773 (0.2648, 6.5%) | 5.2100 (0.4297, 8.2%) | 2.0294 (0.1221, 6.0%) | 2.4283 (0.1723, 7.1%) | no |
| 1,000 | 0.0324 (0.0017, 5.1%) | 0.0367 (0.0015, 4.1%) | 4.1965 (0.2567, 6.1%) | 4.8074 (0.2883, 6.0%) | 2.1003 (0.1060, 5.0%) | 2.3120 (0.1379, 6.0%) | no |
| 2,000 | 0.0326 (0.0011, 3.3%) | 0.0376 (0.0009, 2.5%) | 4.0857 (0.1832, 4.5%) | 4.6238 (0.1650, 3.6%) | 2.0290 (0.0728, 3.6%) | 2.3121 (0.1030, 4.5%) | no |
| 3,000 | 0.0335 (0.0010, 2.9%) | 0.0371 (0.0009, 2.3%) | 4.2979 (0.1891, 4.4%) | 4.6643 (0.1492, 3.2%) | 2.2270 (0.1055, 4.7%) | 2.2816 (0.0850, 3.7%) | no |
| 5,000 | 0.0342 (0.0008, 2.2%) | 0.0362 (0.0007, 1.8%) | 4.3643 (0.1335, 3.1%) | 4.6003 (0.1082, 2.4%) | 2.1894 (0.0788, 3.6%) | 2.1933 (0.0748, 3.4%) | no |

N of panel 6: over 5,000.

## Panel seed 7

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0365 (0.0015, 4.2%) | 0.0358 (0.0018, 5.0%) | 5.0815 (0.4711, 9.3%) | 4.5301 (0.5416, 12.0%) | 2.3870 (0.2379, 10.0%) | 2.1895 (0.2375, 10.8%) | no |
| 1,000 | 0.0350 (0.0014, 4.1%) | 0.0366 (0.0014, 3.8%) | 4.5023 (0.3080, 6.8%) | 4.7181 (0.3830, 8.1%) | 2.2860 (0.0962, 4.2%) | 2.2644 (0.1676, 7.4%) | no |
| 2,000 | 0.0345 (0.0011, 3.1%) | 0.0371 (0.0011, 2.9%) | 4.2789 (0.2327, 5.4%) | 4.8508 (0.1863, 3.8%) | 2.1841 (0.0882, 4.0%) | 2.3432 (0.1108, 4.7%) | no |
| 3,000 | 0.0341 (0.0008, 2.3%) | 0.0371 (0.0010, 2.6%) | 4.4364 (0.1734, 3.9%) | 4.8508 (0.1587, 3.3%) | 2.2343 (0.0704, 3.2%) | 2.3786 (0.0877, 3.7%) | no |
| 5,000 | 0.0337 (0.0006, 1.8%) | 0.0369 (0.0007, 2.0%) | 4.5312 (0.1359, 3.0%) | 4.8921 (0.1408, 2.9%) | 2.2342 (0.0570, 2.5%) | 2.3822 (0.0650, 2.7%) | no |

N of panel 7: over 5,000.

## Panel seed 8

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0366 (0.0020, 5.5%) | 0.0387 (0.0018, 4.6%) | 5.1287 (0.3831, 7.5%) | 5.6469 (0.5601, 9.9%) | 2.4175 (0.1532, 6.3%) | 2.5553 (0.1935, 7.6%) | no |
| 1,000 | 0.0354 (0.0012, 3.5%) | 0.0373 (0.0011, 3.1%) | 4.8744 (0.2897, 5.9%) | 4.8925 (0.3826, 7.8%) | 2.4021 (0.1322, 5.5%) | 2.2774 (0.1120, 4.9%) | no |
| 2,000 | 0.0341 (0.0010, 3.0%) | 0.0366 (0.0008, 2.2%) | 4.4749 (0.2494, 5.6%) | 4.8229 (0.2721, 5.6%) | 2.1942 (0.1044, 4.8%) | 2.2074 (0.0883, 4.0%) | no |
| 3,000 | 0.0341 (0.0008, 2.2%) | 0.0366 (0.0008, 2.1%) | 4.5481 (0.2043, 4.5%) | 4.6694 (0.2113, 4.5%) | 2.1865 (0.0870, 4.0%) | 2.1983 (0.0713, 3.2%) | no |
| 5,000 | 0.0348 (0.0007, 1.9%) | 0.0363 (0.0007, 1.8%) | 4.5991 (0.1497, 3.3%) | 4.6030 (0.1160, 2.5%) | 2.2387 (0.0705, 3.1%) | 2.1452 (0.0647, 3.0%) | no |

N of panel 8: over 5,000.

## Panel seed 9

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0313 (0.0016, 5.2%) | 0.0346 (0.0020, 5.9%) | 4.1893 (0.4525, 10.8%) | 5.3212 (0.7333, 13.8%) | 2.2796 (0.2208, 9.7%) | 2.2239 (0.2912, 13.1%) | no |
| 1,000 | 0.0314 (0.0011, 3.5%) | 0.0372 (0.0018, 5.0%) | 4.3541 (0.3214, 7.4%) | 5.1677 (0.3343, 6.5%) | 2.2773 (0.1899, 8.3%) | 2.3209 (0.1236, 5.3%) | no |
| 2,000 | 0.0330 (0.0012, 3.5%) | 0.0372 (0.0014, 3.7%) | 4.6900 (0.2422, 5.2%) | 5.0235 (0.2557, 5.1%) | 2.2883 (0.1262, 5.5%) | 2.2922 (0.0985, 4.3%) | no |
| 3,000 | 0.0343 (0.0009, 2.7%) | 0.0367 (0.0010, 2.8%) | 4.7525 (0.1931, 4.1%) | 4.9333 (0.2362, 4.8%) | 2.3368 (0.1167, 5.0%) | 2.2439 (0.0756, 3.4%) | no |
| 5,000 | 0.0343 (0.0007, 2.0%) | 0.0362 (0.0007, 1.8%) | 4.7070 (0.1479, 3.1%) | 4.8924 (0.1589, 3.2%) | 2.3134 (0.0767, 3.3%) | 2.2185 (0.0526, 2.4%) | no |

N of panel 9: over 5,000.

## Panel seed 10

| N | V1 mean in-cut: q95 (se, se/q) | V1 mean persistent: q95 (se, se/q) | V1 Newey-West t in-cut: q95 (se, se/q) | V1 Newey-West t persistent: q95 (se, se/q) | V1 cluster t in-cut: q95 (se, se/q) | V1 cluster t persistent: q95 (se, se/q) | every se under 2% |
|---|---|---|---|---|---|---|---|
| 500 | 0.0349 (0.0016, 4.6%) | 0.0370 (0.0018, 5.0%) | 4.4345 (0.2975, 6.7%) | 5.6848 (0.4281, 7.5%) | 2.2182 (0.1654, 7.5%) | 2.4864 (0.1071, 4.3%) | no |
| 1,000 | 0.0345 (0.0013, 3.8%) | 0.0355 (0.0013, 3.6%) | 4.5168 (0.2964, 6.6%) | 5.2489 (0.3142, 6.0%) | 2.1900 (0.1101, 5.0%) | 2.3949 (0.1044, 4.4%) | no |
| 2,000 | 0.0354 (0.0012, 3.3%) | 0.0352 (0.0012, 3.3%) | 4.4341 (0.1830, 4.1%) | 5.0790 (0.2429, 4.8%) | 2.2421 (0.0837, 3.7%) | 2.3809 (0.0878, 3.7%) | no |
| 3,000 | 0.0351 (0.0010, 2.8%) | 0.0348 (0.0008, 2.3%) | 4.5168 (0.1702, 3.8%) | 4.9014 (0.2140, 4.4%) | 2.2665 (0.0693, 3.1%) | 2.3674 (0.0893, 3.8%) | no |
| 5,000 | 0.0348 (0.0007, 1.9%) | 0.0347 (0.0006, 1.8%) | 4.5162 (0.1363, 3.0%) | 4.9154 (0.1502, 3.1%) | 2.2600 (0.0605, 2.7%) | 2.3927 (0.0744, 3.1%) | no |

N of panel 10: over 5,000.

## Result

N = 5,000 (the largest N over the 10 panels); at least one panel needs over 5,000, N = 5,000 is the cost limit.

Total run time: 46 s.
