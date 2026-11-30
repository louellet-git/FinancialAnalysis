# Inputs for the design page of the option insurer (I1)

From the Head of Staff, 2026-11-30 (owner words through it; story E4.S6). I1 starts when Q1 is met. No date.

## The nine points of the page (each in the insurer's terms and in ours)
1. Product: a short option, or a short option with a long option further out (the reinsurance); SPY first;
   tenors, strikes; who the buyer is and why the buyer pays.
2. Pricing: premium = expected claims (real-world measure) + risk load + expenses; where the margin comes from
   (variance risk premium, skew); when it is thin; the rule for when we do not write (the underwriting cycle).
3. Reserves: unearned premium; the reserve for policies in the money, marked each day.
4. Capital: for one policy and the whole book, a 1-in-200 year and named stress events; the rule that stops new
   business at a low capital ratio. Quality owns the standard (I2); the page gives the model.
5. Reinsurance: the long option that caps each loss; its cost against its benefit; the largest loss after it.
6. Accumulation: all policies on one index pay in the same crash; size, tenor ladder, strikes; diversification
   across names is weak in a crash.
7. Reporting like an insurer: premium written and earned, claims, loss ratio, combined ratio, capital ratio; each
   day by code, each week in the scorecard; benchmarks SPY total return and cash.
8. Evidence: the backtest on the Technology harness with the crash periods; "model prices" labels; the Alpaca
   history from 2024-02 (label: Alpaca historical bars, feed of our plan, probably indicative); older crashes from
   the Economics catastrophe set (model prices). A paper record cannot show a rare large claim: the capital comes
   from the scenarios; the paper record shows only that the daily business runs as priced.
9. Envelope: the smallest form is one SPY put credit spread, 1 contract, maximum loss = width less credit, times
   100, inside the cash (control 6f, decided by Quality separately: I3; the two-leg order code follows G3).

## The book (owner word 2026-11-30 14:36 UTC)
- Design capital: 200,000 USD (the scale of the end goal; nothing in the work assumes real money).
- Lines: the index (SPY), sector funds, single companies by industry; say whether rates, gold or oil options
  belong (the only lines that are not one risk with the stock market). For each line: the defined-risk spread
  form, a tenor ladder, strikes, the line limit.
- Two numbers at the design capital: the expected result of a normal year, and the loss in the catastrophe
  scenarios with all equity lines hit together (Economics set). The second number sizes the book.
- The size: the worst case of the book is the sum of the largest losses of its spreads; how many policies on how
  many lines the capital carries under Quality's risk appetite; the premium a year against the capital. If the
  return after the reinsurance cost is small, say so plainly.
- The path: the first policy is one SPY spread (6f); the book needs a later envelope change after I2 and I4.
- Data: check coverage and liquidity for each line in the Alpaca history (open interest, days with trades, the
  bid-ask spread where visible) before a line goes into the design.
- Partners: Quality (risk function), Economics (catastrophes: analysis/macro/calendar/catastrophes.csv, with
  intraday lows, SPY total return and the VIX 21 days after the trough as I asked).
