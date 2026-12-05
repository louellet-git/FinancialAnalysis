Status: Quality and Risk PASS (18:33 UTC): rule 1 is adopted. The plan above the result was committed before the draw (4c2b163; earlier versions fac9eca and bbb5ce3); the result was added after the one draw with seed 17.

# Amendment 7: the check of rule 1 (the delisted branch)

Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md`, amendment 7 (PR 466 and PR 471, merged at 085602c; design blob 18dc8b4).

Changes of this plan before the draw: the first version (fac9eca) named seed 8 and counted any exchange tag; the second (bbb5ce3) had a title rule of Technology that was not the rule of the design. This version follows the merged design (seed 17, the exact title test of PR 471). No draw was made with any seed.

## The plan (written and committed before the draw)

- **Group.** Seen points (the seen candidate list `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, start years 2017 to 2023) where the latest of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f is a 25, 25-NSE or 15-12B, and the 10-K filed at f has a 001- file number.
- **Points file.** The `--delisted-points` output of `fa dcf walkforward --version6 --counts-only --cache <store> --cuts-file analysis/priors/v6_cut_ciks_seen_2026-12-03.csv --delisted-points <file>` (code 9298b67, store 773b91e: 6,541 delisted points), kept to f on or after 2021-07-01 (`awk -F, 'NR==1 || $3>="2021-07-01"'`): 1,977 points, of which 1,871 have a 001- number (the group). The date 2021-07-01 is the date from which every filer has the cover tag (as in `v6_exchange_sample_2026-12-03.md`).
- **Seed: 17** (the design). 100 points without replacement from the 001- group (the seeded shuffle of the tool, the rows sorted by CIK, f and accession first). The other group is not drawn and not fetched (`--common-equity`).
- **Command.** `fa universe exchange-sample --points <the points file> --seed 17 --per-group 100 --store <store> --common-equity`. About 100 paced SEC requests (the 10-K primary documents), saved in the store and pushed before Quality and Risk reproduces the check.
- **"Names an exchange" (the design, "The exact test of a title", PR 471, design blob 18dc8b4).** Each `dei:Security12bTitle` is paired with the `dei:SecurityExchangeName` of the same contextRef (exact tag names). The title is normalised (HTML entities decoded, a no-break space as a space, lower case, one space between words). The first security word decides, each word matched only as a whole word or its plural: the equity words common, ordinary share, capital stock, beneficial interest, share(s), stock (the title counts, except when it contains "common stock purchase" or "ordinary share purchase"); "depositary" (counts only with "ordinary share" or "common" and without "preferred" or "preference"); any other word (note, debenture, bond, preferred, preference, warrant, right, unit) or no word: it does not count. A point names an exchange if one pair has a counting title and a non-empty exchange name (not NONE). Code: `normalise_title`, `is_common_equity`, `names_common_equity` in `rust/src/market/universe_exchange.rs`. Known limit (the design): a company name that is one of the other words ("preferred bank common stock") is decided wrongly; Quality and Risk reviews each printed title.
- **Before the draw.** Quality and Risk runs the final rule on the 200 covers already in the store (the check of amendment 6).
- **The rule (amendment 7, item 2).** If 80 or more of the 100 name an exchange for the common equity, rule 1 is adopted. If fewer than 80, rule 1 is not adopted, and option (a) applies as written (n 560, s90 0.097). A point with no document (a 404) is not counted, and the line is 80% of the points with a document.
- The page prints the title and the exchange of each class of each point, the count, the Wilson 95% interval and the sentence "The check is on filers of 2021 to 2023; the rule applies to the cuts 2012 to 2015."
- No other seed and no second draw.

## The result

Run: 2026-12-03 18:25:05 to 18:26:00 UTC; binary of code 4c2b163; store fa-data 773b91e before the draw, 82d5140 after it (the 100 documents of the draw); 100 paced SEC requests, 0 not found. Quality and Risk passed the title test on the 200 stored covers of the amendment 6 check before the draw (0 differences against its own implementation).

**89 of 100 name an exchange for the common equity (Wilson 95% interval 81.4% to 93.7%). 89 is at or above the line of 80, so rule 1 is adopted.**

The 11 points that are not named, by kind:
- 8 with no cover tag at all (no `dei:Security12bTitle` and no `dei:SecurityExchangeName`): CIK 1014111, 794323, 875357, 1388319, 1001601, 883902, 1593034, 1091596.
- 2 with a common-stock title and no exchange name: CIK 1534120, 1100397.
- 1 with an exchange name and no counting title (QA asked to list these): CIK 68622, "6.5% Notes Due 2056" and "6.75% Notes Due 2057" on the New York Stock Exchange (notes only, so the design rule says not named; a person reads it the same way: the common stock is not on an exchange).
- No point has an exchange with no title in its context (the case of CIK 1005210 in the amendment 6 sample).
- Disclosed (Quality and Risk): 2 of the 89 are fund shares ("shares of breakwave dry bulk shipping etf", "shares of united states gasoline fund, lp"); the class rule of the harness removes funds from the universe. Without them the share is 87 of 98 (88.8%), so the decision does not change.

The page of the tool follows (it prints each title, its exchange and the decision).

# The check of amendment 7: the common equity named on the 10-K cover (group 001-)

seed 17; K 100; drawn 100; requests 100; date 2026-12-03; points without a document 0.

| points with a document | common equity named | not named | share named | Wilson 95% interval | line (80%) | rule 1 |
|---:|---:|---:|---:|---|---:|---|
| 100 | 89 | 11 | 89.0% | 81.4% to 93.7% | 80 | adopted |

The check is on filers of 2021 to 2023; the rule applies to the cuts 2012 to 2015.

## Each point

A class counts by the title test of the design (amendment 7, "The exact test of a title"; `is_common_equity`): the first security word decides (an equity word: common, ordinary share, capital stock, beneficial interest, share(s), stock; unless "common stock purchase" or "ordinary share purchase"; "depositary": only with "ordinary share" or "common" and without "preferred" or "preference"; any other word or none: no). "(no title)": an exchange with no title in its context; "-": no exchange or NONE.

| CIK | f | accession | classes: title [exchange] (counts: c) | common equity named |
|---|---|---|---|---|
| 1534120 | 2022-03-02 | 0001628280-22-004671 | Common Stock, $0.001 Par Value [-] (c) | no |
| 1100397 | 2022-02-14 | 0001493152-22-004469 | Common Stock, par value $0.001 per share [-] (c) | no |
| 1014111 | 2021-08-04 | 0001493152-21-018560 | no tag | no |
| 1156375 | 2023-02-27 | 0001156375-23-000020 | Class A Common Stock $0.01 par value [Nasdaq] (c) | yes |
| 891482 | 2023-03-16 | 0000891482-23-000014 | Common Stock, $0.0001 per Share [The Nasdaq Stock Market LLC] (c) | yes |
| 1133416 | 2022-03-31 | 0001140361-22-012058 | Common Stock, $0.001 Par Value Per Share [The NASDAQ Stock Market] (c) | yes |
| 18498 | 2022-03-23 | 0000950170-22-004397 | Common Stock, $1.00 par value [New York Stock Exchange] (c) | yes |
| 86312 | 2023-02-16 | 0000086312-23-000011 | Common stock, without par value [New York Stock Exchange] (c) | yes |
| 101829 | 2023-02-07 | 0000101829-23-000009 | Common Stock ($1 par value) [New York Stock Exchange] (c); 2.150% Notes due 2030 [New York Stock Exchange] | yes |
| 1065280 | 2022-01-27 | 0001065280-22-000036 | Common stock, par value $0.001 per share [NASDAQ Global Select Market] (c) | yes |
| 750686 | 2023-03-10 | 0000750686-23-000033 | Common Stock, without par value [The NASDAQ Stock Market LLC] (c) | yes |
| 764401 | 2022-10-27 | 0001437749-22-024897 | Common Stock (No Par Value) [New York Stock Exchange] (c) | yes |
| 110471 | 2022-02-24 | 0000110471-22-000008 | Common Stock, $1 Par Value [New York Stock Exchange] (c) | yes |
| 1171486 | 2023-03-03 | 0001437749-23-005274 | Common Units representing limited partner interests [New York Stock Exchange] (c) | yes |
| 714395 | 2022-03-01 | 0000714395-22-000014 | Common Shares, no par value [Nasdaq Global Select Market] (c) | yes |
| 785786 | 2022-11-18 | 0000785786-22-000085 | Common Stock, $0.01 par value [The Nasdaq Global Select Market] (c) | yes |
| 107687 | 2021-10-20 | 0000107687-21-000043 | Common Stock, $0.50 par value per share [New York Stock Exchange] (c) | yes |
| 1326380 | 2022-03-17 | 0001326380-22-000021 | Class A Common Stock [NYSE] (c) | yes |
| 1357459 | 2023-03-22 | 0000950170-23-009226 | Common Stock, $0.01 par value [Nasdaq] (c) | yes |
| 1052752 | 2023-02-23 | 0000950170-23-004172 | Common Stock, $0.01 par value [New York Stock Exchange] (c) | yes |
| 65270 | 2023-06-27 | 0000950170-23-030121 | Common Stock, $0.50 Par Value [New York Stock Exchange] (c) | yes |
| 1374310 | 2023-02-17 | 0001558370-23-001489 | Common Stock, par value $0.01 per share [CboeBZX] (c) | yes |
| 93410 | 2023-02-23 | 0000093410-23-000009 | Common stock, par value $.75 per share [New York Stock Exchange] (c) | yes |
| 850141 | 2023-02-28 | 0001628280-23-005501 | Common Stock, par value $0.001 per share [New York Stock Exchange] (c) | yes |
| 1840776 | 2022-03-24 | 0001840776-22-000024 | Class A common stock, par value $0.0001 per share [The New York Stock Exchange] (c); Warrants, each whole warrant exercisable for one shareof Class A common stock, each at an exercise price of$11.50 per share [The New York Stock Exchange] | yes |
| 764401 | 2021-10-28 | 0001437749-21-024481 | Common Stock (No Par Value) [New York Stock Exchange] (c) | yes |
| 19617 | 2022-02-22 | 0000019617-22-000272 | Common stock [The New York Stock Exchange] (c); Depositary Shares, each representing a one-four hundredth interest in a share of 5.75% Non-Cumulative Preferred Stock, Series DD [The New York Stock Exchange]; Depositary Shares, each representing a one-four hundredth interest in a share of 6.00% Non-Cumulative Preferred Stock, Series EE [The New York Stock Exchange]; Depositary Shares, each representing a one-four hundredth interest in a share of 4.75% Non-Cumulative Preferred Stock, Series GG [The New York Stock Exchange]; Depositary Shares, each representing a one-four hundredth interest in a share of 4.55% Non-Cumulative Preferred Stock, Series JJ [The New York Stock Exchange]; Depositary Shares, each representing a one-four hundredth interest in a share of 4.625% Non-Cumulative Preferred Stock, Series LL [The New York Stock Exchange]; Depositary Shares, each representing a one-four hundredth interest in a share of 4.20% Non-Cumulative Preferred Stock, Series MM [The New York Stock Exchange]; Alerian MLP Index ETNs due May 24, 2024 [NYSE Arca, Inc.]; Guarantee of Callable Fixed Rate Notes due June 10, 2032 of JPMorgan Chase Financial Company LLC [The New York Stock Exchange] | yes |
| 794323 | 2023-02-23 | 0000794323-23-000004 | no tag | no |
| 1405495 | 2022-02-17 | 0001405495-22-000010 | Common Stock (par value $0.01 per share) [NASDAQ Stock Market LLC] (c) | yes |
| 97745 | 2022-02-24 | 0000097745-22-000011 | Common Stock, $1.00 par value [New York Stock Exchange] (c); 0.750% Notes due 2024 [New York Stock Exchange]; 0.125% Notes due 2025 [New York Stock Exchange]; 2.000% Notes due 2025 [New York Stock Exchange]; 1.400% Notes due 2026 [New York Stock Exchange]; 1.450% Notes due 2027 [New York Stock Exchange]; 1.750% Notes due 2027 [New York Stock Exchange]; 0.500% Notes due 2028 [New York Stock Exchange]; 1.375% Notes due 2028 [New York Stock Exchange]; 1.950% Notes due 2029 [New York Stock Exchange]; 0.875% Notes due 2031 [New York Stock Exchange]; 2.375% Notes due 2032 [New York Stock Exchange]; 2.875% Notes due 2037 [New York Stock Exchange]; 1.500% Notes due 2039 [New York Stock Exchange]; 1.875% Notes due 2049 [New York Stock Exchange] | yes |
| 927066 | 2022-02-11 | 0000927066-22-000012 | Common Stock, $0.001 par value [New York Stock Exchange] (c) | yes |
| 879585 | 2022-03-16 | 0001558370-22-003733 | Common Stock, par value $.01 per share [The Nasdaq Stock Market LLC] (c) | yes |
| 875357 | 2022-02-23 | 0000875357-22-000013 | no tag | no |
| 1034670 | 2023-02-16 | 0000950170-23-002977 | Common Stock (par value $1.00 per share) [New York Stock Exchange] (c) | yes |
| 1388319 | 2021-07-16 | 0001185185-21-000986 | no tag | no |
| 1642380 | 2023-04-12 | 0001493152-23-012005 | Common Stock, no par value [Nasdaq] (c) | yes |
| 1396878 | 2022-02-25 | 0001410578-22-000211 | Shares of United States Gasoline Fund, LP [NYSE] (c) | yes |
| 19745 | 2022-02-23 | 0001628280-22-003530 | Common Stock&#8212;par value per share $0.4867 [NYSE] (c) | yes |
| 894315 | 2023-02-23 | 0000950170-23-003924 | Common Shares [New York Stock Exchange] (c); Cumulative Redeemable Preferred Shares [New York Stock Exchange] | yes |
| 1001601 | 2023-03-31 | 0001493152-23-010322 | no tag | no |
| 73124 | 2022-02-28 | 0000073124-22-000071 | Common Stock, $1.66 2/3 Par Value [The NASDAQ Stock Market LLC] (c); Depositary Shares, each representing 1/1,000th interest in a share of Series E Non-Cumulative Perpetual Preferred Stock [The NASDAQ Stock Market LLC] | yes |
| 861878 | 2022-02-24 | 0001628280-22-003634 | Common Stock, par value $0.01 per share [Nasdaq Global Select Market] (c) | yes |
| 8858 | 2021-08-13 | 0000008858-21-000036 | Common stock, par value $1.00 per share [Nasdaq Global Select Market] (c) | yes |
| 1610940 | 2022-09-26 | 0001213900-22-058879 | Shares of Breakwave Dry Bulk Shipping ETF [NYSE Arca, Inc.] (c) | yes |
| 1819989 | 2022-03-04 | 0000950170-22-002861 | Common Stock, par value $0.001 per share [The Nasdaq Stock Market LLC] (c); Warrants, each whole warrant exercisable for one share of Common Stock at an exercise price of $11.50 per whole share [The Nasdaq Stock Market LLC] | yes |
| 76334 | 2021-08-25 | 0000076334-21-000187 | Common Shares, $.50 par value [New York Stock Exchange] (c) | yes |
| 1476963 | 2023-03-31 | 0001558370-23-005289 | Common Stock, $0.0002 par value per share [NASDAQ] (c) | yes |
| 78003 | 2023-02-23 | 0000078003-23-000024 | Common Stock, $.05 par value [New York Stock Exchange] (c); 1.000% Notes due 2027 [New York Stock Exchange] | yes |
| 1285785 | 2023-02-23 | 0001618034-23-000003 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 1408100 | 2023-02-22 | 0001408100-23-000055 | Common Stock, $.0001 par value [NYSE] (c) | yes |
| 1265131 | 2022-02-15 | 0001558370-22-001187 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 39020 | 2022-07-14 | 0001185185-22-000822 | Common Stock (par value $1.00 per share) [NASDAQ] (c) | yes |
| 773141 | 2022-02-01 | 0000773141-22-000012 | Common Stock, $.01 par value [New York Stock Exchange] (c); 6.000% Senior Notes due January 2043 [New York Stock Exchange] | yes |
| 1095651 | 2023-02-22 | 0001558370-23-001675 | Common Stock, $0.001 par value [New York Stock Exchange] (c); 8.00% Series D Cumulative Redeemable Preferred Stock, $0.001 par value [New York Stock Exchange]; 7.65% Series G Cumulative Redeemable Preferred Stock, $0.001 par value [New York Stock Exchange]; 7.50% Series I Cumulative Redeemable Preferred Stock, $0.001 par value [New York Stock Exchange] | yes |
| 910521 | 2023-05-26 | 0000910521-23-000016 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 940944 | 2021-07-23 | 0000940944-21-000041 | Common Stock, without par value [New York Stock Exchange] (c) | yes |
| 823768 | 2022-02-15 | 0001558370-22-001179 | Common Stock [New York Stock Exchange] (c) | yes |
| 899715 | 2023-02-27 | 0000899715-23-000044 | Common Shares, $.01 par value [New York Stock Exchange] (c) | yes |
| 30625 | 2023-03-07 | 0000030625-23-000077 | Common Stock, $1.25 Par Value [New York Stock Exchange] (c) | yes |
| 928022 | 2022-02-24 | 0000928022-22-000027 | Common Stock, $0.01 par value [New York Stock Exchange] (c) | yes |
| 1043219 | 2023-02-16 | 0001628280-23-003895 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c); 6.95% Series F Fixed-to-Floating Rate Cumulative Redeemable Preferred Stock [New York Stock Exchange]; 6.50% Series G Fixed-to-Floating Rate Cumulative Redeemable Preferred Stock [New York Stock Exchange]; 6.75% Series I Fixed-to-Floating Rate Cumulative Redeemable Preferred Stock [New York Stock Exchange] | yes |
| 883902 | 2023-02-24 | 0000883902-23-000006 | no tag | no |
| 1593034 | 2023-03-06 | 0001593034-23-000007 | no tag | no |
| 1007019 | 2022-01-31 | 0001493152-22-002765 | Common Stock, Par Value $0.001 Per Share [NASDAQ] (c) | yes |
| 1091596 | 2023-04-17 | 0001437749-23-010351 | no tag | no |
| 1299709 | 2023-08-29 | 0001299709-23-000198 | Common stock, $.01 par value [New York Stock Exchange] (c) | yes |
| 867773 | 2022-02-25 | 0000867773-22-000016 | Common Stock, $0.001 par value per share [The Nasdaq Stock Market LLC] (c) | yes |
| 714310 | 2022-02-28 | 0000714310-22-000063 | Common Stock, no par value [The Nasdaq Stock Market LLC] (c); Non-Cumulative Perpetual Preferred Stock, Series A, no par value [The Nasdaq Stock Market LLC]; Non-Cumulative Perpetual Preferred Stock, Series B, no par value [The Nasdaq Stock Market LLC] | yes |
| 1328237 | 2023-02-24 | 0001564590-23-002358 | Common Units of Beneficial Interest [NYSE Arca, Inc.] (c) | yes |
| 721371 | 2023-08-15 | 0000721371-23-000060 | Common shares (without par value) [New York Stock Exchange] (c) | yes |
| 819793 | 2023-02-24 | 0000819793-23-000010 | Class A Common Stock, $0.001 par value per share [NYSE] (c); Class B Common Stock, $0.001 par value per share [NYSE] (c) | yes |
| 357294 | 2022-01-04 | 0001437749-22-000287 | Class A Common Stock $0.01 par value per share [New York Stock Exchange] (c); Preferred Stock Purchase Rights(1) [New York Stock Exchange]; Depositary Shares each representing 1/1,000th of a share of 7.625% Series A Preferred Stock [Nasdaq] | yes |
| 1157647 | 2023-03-10 | 0001387131-23-003325 | Common Stock, $0.01 par value per share [NASDAQ] (c) | yes |
| 821189 | 2023-02-23 | 0000821189-23-000015 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 912242 | 2022-02-25 | 0000912242-22-000003 | Common Stock, $0.01 Par Value [New York Stock Exchange] (c) | yes |
| 70487 | 2022-03-04 | 0001437749-22-005273 | Common Stock, $.001 par value [NASDAQ] (c) | yes |
| 7789 | 2023-02-13 | 0000007789-23-000013 | Common stock, par value $0.01 per share [The New York Stock Exchange] (c); Depositary Shrs, each representing 1/40th intrst in a shr of 5.875% Non-Cum. Perp Pref Stock, Srs E [The New York Stock Exchange]; Depositary Shrs, each representing 1/40th intrst in a shr of 5.625% Non-Cum. Perp Pref Stock, Srs F [The New York Stock Exchange] | yes |
| 800240 | 2023-03-01 | 0001564590-23-002902 | Common Stock, par value $0.01 per share [NASDAQ] (c) | yes |
| 1545654 | 2022-02-25 | 0001545654-22-000008 | Common Stock, without par value [New York Stock Exchange] (c) | yes |
| 1156039 | 2023-02-15 | 0001156039-23-000007 | Common Stock, Par Value $0.01 [New York Stock Exchange] (c) | yes |
| 104169 | 2023-03-17 | 0000104169-23-000020 | Common Stock, par value $0.10 per share [NYSE] (c); 2.550% Notes Due 2026 [NYSE] | yes |
| 1042893 | 2022-02-23 | 0000950170-22-001780 | Common Stock, $.01 par value per share [New York Stock Exchange] (c) | yes |
| 832428 | 2023-02-24 | 0000832428-23-000009 | Class A Common Stock, par value $0.01 per share [NASDAQ Global Select Market] (c) | yes |
| 1324424 | 2023-02-10 | 0001324424-23-000007 | Common stock, $0.0001 par value [Nasdaq Stock Market LLC] (c) | yes |
| 715957 | 2022-02-24 | 0001564590-22-006589 | Common Stock, no par value [New York Stock Exchange] (c); 2019 Series A Corporate Units [New York Stock Exchange] | yes |
| 1515816 | 2023-02-23 | 0001171520-23-000122 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c); 7.50% Series A Cumulative Redeemable Preferred Stock, par value $0.01 per share [NYSE American] | yes |
| 1692819 | 2022-02-25 | 0001692819-22-000005 | Common stock, par value $0.01 per share [New York Stock Exchange] (c); Warrants [New York Stock Exchange] | yes |
| 850429 | 2022-03-11 | 0000850429-22-000007 | Common Stock [New York Stock Exchange] (c) | yes |
| 1524472 | 2023-02-24 | 0001524472-23-000009 | Common Stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 944148 | 2023-02-24 | 0001628280-23-005024 | Common Stock, $0.01 Par Value [New York Stock Exchange] (c) | yes |
| 945394 | 2022-02-24 | 0000945394-22-000015 | Common Shares of Beneficial Interest [The Nasdaq Stock Market LLC] (c) | yes |
| 752642 | 2023-02-28 | 0001493152-23-006265 | Common Stock, $.10 par value [New York Stock Exchange] (c); 6.375% Series D Cumulative Redeemable Preferred Stock, $.10 par value [New York Stock Exchange] | yes |
| 784199 | 2023-02-23 | 0000784199-23-000040 | Common Stock, $0.01 par value [New York Stock Exchange] (c) | yes |
| 744825 | 2022-03-30 | 0001437749-22-007687 | Common Stock No Par Value [NYSE] (c) | yes |
| 60086 | 2022-02-08 | 0000060086-22-000007 | Common stock, par value $0.01 per share [New York Stock Exchange] (c) | yes |
| 794170 | 2021-12-17 | 0000794170-21-000079 | Common Stock (par value $.01) [New York Stock Exchange] (c) | yes |
| 1000697 | 2022-02-24 | 0001193125-22-051509 | Common Stock [New York Stock Exchange] (c) | yes |
| 1016281 | 2022-03-02 | 0001016281-22-000046 | Common Stock, Par Value $.01 Per Share [New York Stock Exchange] (c) | yes |
| 84748 | 2023-03-01 | 0000084748-23-000019 | Common Stock, [New York Stock Exchange] (c) | yes |
| 68622 | 2022-02-24 | 0000068622-22-000004 | 6.5% Notes Due 2056 [New York Stock Exchange]; 6.75% Notes Due 2057 [New York Stock Exchange] | no |
