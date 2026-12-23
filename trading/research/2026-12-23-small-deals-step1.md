# Small purchase offers, step 1: the gain that open deals offer today

Head of Fundamental Research (louellet-git), 2026-12-23. Ticket `T-20261223-small-deals-step1`. Page of the idea: `2026-12-23-niches.md`, section 5. This text is written before a price is read. No order is sent.

**Status: STOPPED, 2026-12-23. Only 4 deals count, and the rule needs 15. No price was read.**

## Method
1. **The deals.** SEC index files, filings from 2026-06-23 to 2026-12-22, forms DEFM14A, PREM14A, DEFM14C, PREM14C and SC 14D9 (no amendments). One row for each target. A deal counts when:
   - the offer is cash only, with a fixed amount for each share (a deal with an added right to a later payment counts at its cash amount, and the page gives the number of such deals);
   - the offer price x the shares of the cover page is below 500 million USD;
   - the target is on NYSE, Nasdaq or AMEX, and no Form 25 is filed;
   - the deal is not ended by a filing.
2. **The price.** The median ask between 15:00 and 15:05 UTC on 2026-12-23 (feed `sip`, read 15 minutes later or more), read at run time and not kept. If the market has no ask then, the next open day at the same time.
3. **The time to the close.** The date that the filing or a later 8-K expects. For a quarter: its last day. For a tender offer: its end date. With no date: 105 days after the announcement. Not less than 5 days.
4. **The gain of a deal** = offer price / ask - 1 - (3-month bill rate x days / 365).

## Rule
- **Stop if the mean over the deals is below 1.6%.** The niche closes, and the research line closes with it.
- If the mean is 1.6% or more: no step 2. The next step is a question for the owner about borrowed money on paper (decision of the Head of Staff, 2026-12-23).
- Fewer than 15 deals: the page says that the number is not sufficient, and the niche does not go on.

**For information, with no rule:** the count, the median, the lowest and the highest gain, the mean without the deals above 15%, and the number of deals with a negative gain.
A large gain usually means that the market expects a failure or a delay. So a mean above 1.6% that comes from a few such deals is not evidence of an edge, and the page says so if it occurs.
**What this step does not see:** the loss of the deals that fail, the higher second offers, and the past.

## Result (2026-12-23)
**The niche stops because there are too few deals.** The rule above needs 15. No price can change this, so the ask prices were not read and there is no mean.

| Step | Number |
|---|---|
| Filings of the five forms, 2026-06-23 to 2026-12-22 | 235 |
| Targets (one for each company) | 170 |
| Out by name: 21 shell companies (SPAC), 1 fund | 22 |
| Out by the filing list: completed 51, Form 25 without a completion item 6, not on the three exchanges 17 | 74 |
| Out after the document: above 500 million USD 24, paid in shares 20, the filer is the buyer 12, sale of assets 6, cash and shares 4, a part of the shares only 3, new home country 1 | 70 |
| **Deals that count** | **4** |

| Company | Offer, USD | Value, million USD | Expected close |
|---|---|---|---|
| Lifecore Biomedical (LFCR), with a right to a later payment | 6.28 | 238.0 | 2026-12-31 |
| Oatly (OTLY), for each ADS | 4.13 | 131.8 | 2027-01-13 |
| Research Solutions (RSSS) | 3.25 | 113.5 | 2027-03-31 |
| Ultralife (ULBI) | 16.00 | 266.6 | 2026-12-30 |

**What the count shows**
- Deals close fast: 51 of the 170 targets, of each size, completed before 2026-12-22. And 24 of the 28 open cash deals are above 500 million USD. So few small deals are open on one day.
- With 4 deals, one failed deal decides the result. The niche cannot spread this risk, also if the mean gain is good.
- The count is not near the limit. One doubtful deal (DDI: 805 million USD with all shares, 265 million USD for the shares that the buyer does not have) gives 5. Without a size limit, the count is 28.
- One of the 4 is not a normal purchase: the offer for OTLY exists because Swedish law orders it, and the directors tell the owners to refuse it.

**Not checked**
- The 22 names that are out by name only (each has "Acquisition", "Merger", "SPAC" or "Fund" in its name, or is a known shell company).
- The documents of the 74 targets that are out by the filing list, except one.
- Filings of 2026-12-23, and later filings of most of the 70 targets.
- Offers with none of the five forms in the window.

Work: one agent, 303 SEC requests, each with status 200. The list is not in the repo; the accession numbers are LFCR 0001140361-26-043742, OTLY 0001193125-26-470867, RSSS 0001140361-26-048888, ULBI 0001437749-26-033810.

**Next:** none. By the decision of the Head of Staff (2026-12-23), the research line closes when this step stops.
