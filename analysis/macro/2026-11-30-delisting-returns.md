# When a Company Leaves the Market: The Last Return, by Exit Reason

*Evidence from published studies for the company test (M2): the return of a US stock from its last traded price to its final value, by the reason for its exit, and how often each reason occurs. For a third row beside the two bounds of M2 (-100% and the market return).*

The answer: the exit reason decides the last return. A merger paid about +2% after the last price. A delisting for poor performance (failure, bankruptcy, a drop by the exchange for cause) lost about 30% on average: NYSE and AMEX from 1962 to 1993 (Shumway), and all three exchanges from 1970 to 2011 (Boualam, Gomes and Ward). The second study shows more loss after 2000 (-36.5% equal weight, -42.3% value weight, 2000 to 2011). By our division of the counts of two studies (1975 to 2012 and 1980 to 2020), mergers are about 53 to 60% of all exits, and exits for cause about 37 to 45%. A test may use -30% for a performance exit and +2% for a merger as labelled assumptions, with -42% as a severe case and -100% as the worst bound. The other exit reasons have no strong number.

## The last return, by exit reason

**Table 1: The return from the last traded price to the final value.** See that the merger rows and the performance row of Boualam, Gomes and Ward rest on thousands of exits; the other rows are small.

| Exit reason (CRSP delisting codes) | Last return | Sample, years | Source |
|---|---|---|---|
| Merger (200-240) | +1.94% (t 7.85) | NYSE and AMEX, 1962-1993, 2,147 exits | Shumway (1997), Table I |
| Merger (200-240) | +2.31% (t 11.87) | Nasdaq (the Nasdaq years of the sample not read), 1,934 exits | Shumway (1997), Table I |
| Performance (500, 520-584), with prices from the over-the-counter market after the exit | -29.9% mean, -31.3% median (std 48.9) | NYSE and AMEX, from 1962, 734 exits | Shumway (1997), Table V |
| Performance (500, 550, 552, 560, 561, 574, 580, 584) | -28% equal weight, -30% value weight | CRSP monthly, NYSE, AMEX and Nasdaq, 1970-2011, 5,994 exits; returns above +100% dropped, winsorized at 1% and 99% | Boualam, Gomes and Ward (2012) |
| The same, 2000-2011 only | -36.5% equal weight, -42.3% value weight | The same | Boualam, Gomes and Ward (2012) |
| Performance, Nasdaq | -55% (the abstract says "a corrected return of -55 percent") | Nasdaq; method and years not read | Shumway and Warther (1999), abstract only |
| Move to another exchange (300-390) | -0.74% (t -0.93) NYSE and AMEX; +2.29% Nasdaq | 326 and 284 exits | Shumway (1997), Table I |
| Liquidation (400) | +1.00% (t 0.79) NYSE and AMEX; -11.10% (t -2.59) Nasdaq | 42 and 37 exits | Shumway (1997), Table I |
| Voluntary exit, going private, deregistration | no number found | - | - |

- The two performance rows use different code sets: Shumway includes codes 570-573 (voluntary exits in later studies); Boualam, Gomes and Ward do not. Boualam, Gomes and Ward cite Shumway, so the two are not fully independent.
- In Shumway's NYSE and AMEX sample, CRSP had a last return for only 120 of 1,029 performance exits; the -29.9% comes from prices that he added from the over-the-counter market, and 84 firms that became worthless (-100%). He notes that some exits with a return above -100% "actually became worthless" later.
- After an exit, the fall can go on: 55 NYSE stocks delisted in 2002 lost about 20% more in 60 trading days on the Pink Sheets (Macey, O'Hara and Pompilio, 2004). This is one year and a small sample.

## How often each exit occurs

**Table 2: Base rates of exit.** See that mergers are the larger share, and that exits for cause were a larger share for young firms before 1997.

| Measure | Value | Sample | Source |
|---|---|---|---|
| Exits a year, 1981-2020 (mean) | 473 of 5,108 listed (about 9.3% a year): mergers 253 (about 5.0%), cause 177 (about 3.5%), voluntary 12, unknown 33 (the parts of the printed average row are rounded; they sum to 475) | US common stocks, NYSE, AMEX, Nasdaq | Eckbo and Lithell (2025), Table A1; the shares are our division |
| Exit rate, share of the listings of the year before | 7.29% (1975-1996), 9.49% (1997-2012); mergers 3.92% to 5.64%; cause 3.25% to 3.50% | CRSP, 1975-2012 | Doidge, Karolyi and Stulz (2015) |
| Share of exits for cause | 45% (1975-1996), 37% (1997-2012) | The same | Doidge, Karolyi and Stulz (2015) |
| Young firms (listed for a short time) | 1977-1996: 40% merger, 58% cause; after 1996: 55% merger, 41% cause | The same | Doidge, Karolyi and Stulz (2015) |
| Firms that leave Compustat each year | performance delistings 2.75%, non-performance delistings 4.07%, other disappearances 1.65% | Compustat, 1980-2018 | Easton, Kapons, Kelly and Neuhierl (2020) |

## What the company test may use

| Number | Use in M2 | Why |
|---|---|---|
| Performance exit: -30% | Yes, as a labelled assumption (the central case) | Two linked studies: Shumway (734 exits, 71% with an observed price) and Boualam, Gomes and Ward (5,994 exits); the fill of -30% for NYSE and AMEX is used by Linnainmaa and Roberts (2016, NBER w22894) and in the CRSP data set of the SAFE Research Datacenter (2025) |
| Performance exit: -42% (value weight, 2000-2011) | Yes, as the severe case | Recent years were worse than the long average (one study, all three exchanges) |
| Performance exit: -100% | The worst bound (it is already a bound of M2) | Some firms became worthless after the exit |
| Merger: +2% | Yes, as a labelled assumption | Two exchanges, about 2,000 exits each, t above 7 |
| Nasdaq performance: -55% | Only as a sensitivity | We read only the abstract |
| Move, liquidation, voluntary, going private | No: use 0% with the bounds of M2 | Small samples or no number |

The third row needs the exit reason of each gone company. The free SEC archive can give it (for example a merger filing or a filing that ends the registration); this is a step for M2, and a company with no known reason keeps the two bounds. A rule of a fixed number is weaker than the CRSP method of published tests (the mean last return by exchange and exit code over the past 60 months), which needs CRSP data that we do not have.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) Most numbers are from 1962 to 2011; the strongest recent number ends in 2011 | The last 15 years can differ | Economics | stated |
| (b) Not read: Beaver, McNichols and Price (2007); Fama and French (2004); the full text of Shumway and Warther (1999); a CRSP code table | No number from them; the code groups come from the studies that we read | Economics | stated |
| (c) The numbers are means over many firms | One firm can lose all or gain | Economics | stated |
| (d) CRSP codes 570-573 are voluntary exits, not performance | A test that groups all 500s as performance overstates the loss | Fundamental Research | at the M2 build |

Sources (all read on 2026-11-30): Shumway, T. (1997), "The Delisting Bias in CRSP Data", Journal of Finance 52(1), 327-340 (author copy, tylergshumway.org); Boualam, Y., Gomes, J. and Ward, C. (2012), AEA 2013 conference paper (aeaweb.org); Shumway, T. and Warther, V. (1999), Journal of Finance, abstract only (IDEAS); Eckbo, B. E. and Lithell, M. (2025), "Merger-Driven Listing Dynamics", JFQA 60(1), 209-257 (open access); Doidge, C., Karolyi, G. A. and Stulz, R. (2015), NBER working paper 21181; Easton, P., Kapons, M., Kelly, P. and Neuhierl, A. (2020), Columbia working paper; Macey, J., O'Hara, M. and Pompilio, D. (2004), NBER conference paper; Linnainmaa, J. and Roberts, M. (2016), NBER working paper 22894; SAFE Research Datacenter (2025), "Information on the preprocessed CRSP data set" (datacenter.safe-frankfurt.de). The quotes and addresses: the research notes of this row (not committed; they hold long quotes).
