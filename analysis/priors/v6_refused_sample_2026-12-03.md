# Version 6: a sample of the equity-weight refusals, with the inputs of the fixed point (finding F5c)

Question (finding F5c of Quality and Risk): why does the equity weight have no fixed point ("no fixed point of the equity weight: the model equity is not positive")? These refusals are 2.3% of the candidates in 2012, 13.1% in 2015, 13.9% in 2016 and 14.3% to 17.4% in 2017 to 2023.

Sample rule (fixed before the run): the first 10 equity-weight refusals by numeric CIK of the start year 2015 (blind list `analysis/priors/v6_cut_ciks_2026-12-02.csv`) and of the start year 2016 (a list from the store CIKs, `fa universe cuts --from-store --cut-years 2016..2016`, like the seen list; not the index files). Standard template only. The rules of Quality and Risk for a blind start year apply: refused points only; no price after f, no return, no close and no model value. The proxy price at t0 (the float date in the 10-K of f) is an input of the fixed point and is printed.

Commands (counts-only path; no blind read):
- `fa dcf walkforward --version6 --counts-only --cache STORE --cuts-file analysis/priors/v6_cut_ciks_2026-12-02.csv --refused-sample 10 --refused-years 2015`
- `fa dcf walkforward --version6 --counts-only --cache STORE --cuts-file CUTS_2016 --refused-sample 10 --refused-years 2016`

Store commit: 54967b1b6f953c374c187b0bc16ae985c52d3b82. Code commit: a9a1dcf8ec344e6cd8ebc20c50bf5bda3a434d55. The equity-weight counts of the 2015 run are the counts of `analysis/priors/v6_counts_2026-12-03.md` (109 / 138 / 573 / 763 / 878). The 2016 list gives 882 of 6,363 candidates (13.9%).

## Start year 2015
Refused points only. Amounts in US$ million, shares in million, prices in US$ at t0 (the float date of the 10-K of f). Net claims = debt + leases - cash and investments (the claims that the model subtracts). Margin = the free cash flow margin of the model (free cash flow before stock compensation and before interest, over revenue): start and target. Model EV = model equity + net claims. The start is the weight 1; the end is the end point of the iteration, where the model equity is not positive. The page has no market data after f and no model value.

| CIK | start year | f | t0 | template | revenue | margin start | margin target | debt | cash | net claims | shares | proxy price at t0 | market equity at t0 (proxy) | model EV at start | model equity at start | model EV at end | model equity at end | steps |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2098 | 2015 | 2015-03-06 | 2014-06-30 | standard | 107.2 | 0.013 | 0.007 | 24.1 | 2.3 | 21.9 | 3.5 | 14.10 | 49.7 | 9.5 | -12.4 | 21.1 | -0.8 | 21 |
| 2488 | 2015 | 2015-02-19 | 2014-06-28 | standard | 5506.0 | -0.005 | 0.004 | 2374.0 | 1040.0 | 1334.0 | 768.0 | 3.34 | 2568.9 | -2094.9 | -3428.9 | -4766.4 | -6100.4 | 21 |
| 3570 | 2015 | 2015-02-20 | 2014-06-30 | standard | 268.0 | 0.030 | 0.030 | 9806.1 | 1747.6 | 8058.5 | 236.7 | 68.44 | 16202.3 | -4958.7 | -13017.2 | -11709.5 | -19768.0 | 21 |
| 4447 | 2015 | 2015-02-27 | 2014-06-30 | standard | 11439.0 | -0.042 | -0.040 | 5987.0 | 2444.0 | 3543.0 | 307.7 | 93.03 | 28624.0 | -7739.9 | -11282.9 | -13475.3 | -17018.3 | 21 |
| 6201 | 2015 | 2015-02-25 | 2014-06-30 | standard | 42650.0 | -0.028 | -0.025 | 17963.0 | 7303.0 | 10660.0 | 714.0 | 44.50 | 31773.6 | -38509.8 | -49169.8 | -88654.7 | -99314.7 | 21 |
| 7332 | 2015 | 2015-02-26 | 2014-06-30 | standard | 4038.0 | 0.022 | -0.029 | 6967.0 | 53.0 | 6914.0 | 352.4 | 41.31 | 14559.5 | -3806.0 | -10720.0 | -9382.5 | -16296.5 | 21 |
| 8411 | 2015 | 2014-11-13 | 2014-03-31 | standard | 1174.0 | -0.179 | -0.076 | 1742.1 | 80.1 | 1662.0 | 65.2 | 49.72 | 3241.7 | -3360.2 | -5022.2 | -7519.7 | -9181.7 | 21 |
| 12239 | 2015 | 2015-03-30 | 2014-06-30 | standard | 0.0 | 0.030 | 0.030 | 0.0 | 0.8 | -0.8 | 28.6 | 1.74 | 49.7 | -190.7 | -189.9 | -448.3 | -447.5 | 21 |
| 14177 | 2015 | 2015-01-16 | 2014-04-18 | standard | 133.4 | -0.025 | -0.011 | 0.0 | 0.2 | -0.2 | 9.1 | 1.89 | 17.2 | -55.3 | -55.1 | -126.1 | -125.9 | 21 |
| 16099 | 2015 | 2014-11-12 | 2014-02-12 | standard | 394.4 | -0.018 | 0.003 | 0.8 | 2.8 | -2.0 | 28.4 | 4.23 | 120.4 | -13.0 | -11.0 | -15.0 | -13.0 | 21 |

## Start year 2016

| CIK | start year | f | t0 | template | revenue | margin start | margin target | debt | cash | net claims | shares | proxy price at t0 | market equity at t0 (proxy) | model EV at start | model equity at start | model EV at end | model equity at end | steps |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 2488 | 2016 | 2016-02-18 | 2015-06-27 | standard | 3991.0 | -0.026 | 0.003 | 2255.0 | 785.0 | 1470.0 | 792.0 | 2.02 | 1597.5 | -1678.7 | -3148.7 | -3601.7 | -5071.7 | 21 |
| 3570 | 2016 | 2016-02-19 | 2015-06-30 | standard | 270.9 | 0.029 | 0.029 | 16804.3 | 1201.1 | 15603.2 | 235.6 | 67.06 | 15801.6 | -5290.0 | -20893.3 | -12312.7 | -27916.0 | 21 |
| 6201 | 2016 | 2016-02-24 | 2015-06-30 | standard | 40990.0 | -0.006 | -0.016 | 20807.0 | 6254.0 | 14553.0 | 643.6 | 44.77 | 28816.4 | -20791.9 | -35344.9 | -48356.5 | -62909.5 | 21 |
| 6494 | 2016 | 2016-03-29 | 2015-06-30 | standard | 13.2 | -0.002 | -0.023 | 0.0 | 5.6 | -5.6 | 72.3 | 0.05 | 3.9 | -13.9 | -8.3 | -32.4 | -26.8 | 21 |
| 7332 | 2016 | 2016-02-26 | 2015-06-30 | standard | 3133.0 | -0.041 | -0.020 | 4729.0 | 15.0 | 4714.0 | 380.5 | 22.31 | 8490.5 | -2474.1 | -7188.1 | -5592.4 | -10306.4 | 21 |
| 10048 | 2016 | 2015-12-16 | 2015-03-31 | standard | 17.5 | -0.190 | -0.036 | 3.4 | 9.7 | -12.5 | 8.3 | 1.18 | 9.8 | -31.2 | -18.7 | -68.7 | -56.2 | 21 |
| 12239 | 2016 | 2016-03-29 | 2015-06-30 | standard | 0.0 | 0.029 | 0.029 | 0.0 | 0.1 | -0.1 | 2.5 | 10714.80 | 27213.9 | -1180.6 | -1180.4 | -2803.6 | -2803.4 | 21 |
| 16099 | 2016 | 2015-11-09 | 2015-02-11 | standard | 394.1 | -0.011 | -0.006 | 0.0 | 1.5 | -1.5 | 28.6 | 3.45 | 98.9 | -134.9 | -133.4 | -316.2 | -314.7 | 21 |
| 18172 | 2016 | 2016-03-15 | 2015-12-31 | standard | 770.8 | 0.004 | 0.009 | 321.8 | 11.1 | 310.7 | 23.8 | 3.54 | 84.1 | 115.6 | -195.1 | 300.9 | -9.8 | 21 |
| 22252 | 2016 | 2016-05-02 | 2015-07-31 | standard | 4.4 | -0.059 | -0.118 | 0.0 | 0.7 | -0.7 | 14.6 | 1.57 | 23.0 | -17.5 | -16.8 | -40.5 | -39.8 | 21 |

## Reading

- In 18 of the 20 rows the model EV is negative at the weight 1, before the model subtracts a claim. Six rows have no debt. So the main cause is a negative flow value, not debt that is larger than the EV.
- In 2 rows (2015 CIK 2098, 2016 CIK 18172) the model EV is positive and smaller than the net claims at the end of the iteration. This is the claims pattern.
- In 13 of the 20 rows the start margin (free cash flow before stock compensation and before interest) is below 0. In the other rows the margin is near 0 or small and the EV is negative too. The page does not show the stock compensation, the acquisition charge or the reinvestment that the model subtracts after the margin, so it does not name the cause in those rows.
- The iteration does not oscillate: all rows take 21 steps. In the 18 rows with a negative EV at the start, the EV at the end is more negative. When the equity weight falls, the discount rate falls, and a negative flow value becomes more negative. In the 2 claims rows the EV rises but stays below the net claims. No weight gives a positive equity.
- Six CIKs are in both samples (2488, 3570, 6201, 7332, 12239, 16099) with the same pattern. This is a persistence of the same companies, not a new cause in 2016.
- A scale problem: CIK 12239 has revenue 0 in both years. In 2016 its proxy price at t0 is 10,714.80 US$ (market equity 27,214 million on 2.5 million shares) and the point passed the scale filter of A-205 (in 2015: 1.74 US$ on 28.6 million shares). The filter did not flag it. This is a separate finding for the scale filter; it does not change the refusal (the model EV is negative).

Limits: 10 rows for each year by CIK order show a pattern. They do not give the share of each cause among the 878 (2015) or the 882 (2016) refusals. The 2016 list comes from the store CIKs, so its share (13.9%) is not fully comparable with 2015 (index files).
