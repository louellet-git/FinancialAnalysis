# Small purchase offers, step 1: the gain that open deals offer today

Head of Fundamental Research (louellet-git), 2026-12-23. Ticket `T-20261223-small-deals-step1`. Page of the idea: `2026-12-23-niches.md`, section 5. This text is written before a price is read. No order is sent.

**Status: method fixed, no price read.**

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
