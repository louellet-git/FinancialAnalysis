# The first policy of the option insurer: a measurement (row I4)

Not reviewed yet: the gate of Quality and Risk is open. Head of Quant Research (louellet-git), 2026-12-22. Ticket
`T-20261222-insurer-backtest`. Hypothesis file: `trading/hypotheses/insurer-put-spread-v1.toml`.

**This is a measurement. It gives no verdict on the edge.** The registered power is 0.22 for the full history and 0.05 for the
bar part, below the 0.5 of row A1.

**Answer first.** One SPY put credit spread at a time, by the rules of control 6f, lost money after costs in the measurement:
-4,119 USD on 490 closed spreads from 1993 to 2026, or -8.4 USD a spread (model prices; measurement, no verdict on the edge).
The result does not include the interest on the cash for the assignment. That cash alone earned 59,267 USD in the same months
(the policy strike x 100, scaled to a SPY price of 730.20, on each day with or without a spread). With the spreads the sum is
55,148 USD. So the policy did not earn more than its benchmark, cash. The premium was larger than the claims by 16.2 USD a
spread, but the costs were 24.6 USD a spread. This policy is a test of the order pipe. It is not a source of income.

## 1. The run
- Command: `fa trade insurer --bars`, cache only. One run, 2026-12-22. Hypothesis commit `7f77f22c`, code commit `2c338200`,
  both pushed before the run. Store commit `ca852649`. Output: `data/insurer-put-spread-v1/run-of-record.txt`.
- Policy: short put at 97% of the price, long put 5 USD lower, 35 days, one contract, one open spread. Exits of 6f: SPY at or
  below the short strike plus 1%, a small extrinsic value, or the last trading day before the expiry.
- No value was changed after the run.

## 2. Results with model prices, 1993-01-29 to 2026-11-18
**Table 1: the full history, one contract, USD.** Measurement, no verdict on the edge.

| Item | Total | For each spread |
|---|---|---|
| Premium | 61,132 | 124.8 |
| Claims | 53,197 (loss ratio 87.0%) | 108.6 |
| Costs | 12,054 (expense ratio 19.7%) | 24.6 |
| Result after costs, without interest on cash | -4,119 (combined ratio 106.7%) | -8.4 |
| For comparison: interest on the assignment cash, same months (^IRX) | 59,267 | not applicable |

- Mean month -10.18 USD, Newey-West t -1.76, 407 months. With the open spread at its mark the total is -4,142 USD. With the
  volatility 2.35 points lower (the low side of the model error) it is -7,368 USD.
- 252 spreads closed at the distance trigger and 238 at the last day. No spread had its full loss.
- 190 permitted entry days gave no entry, because the credit was below 3 times the model error.
- The largest fall of the cumulative result was 5,054 USD. The 2000-2002 window lost 2,498 USD and the 2007-2009 window 1,451 USD.
- Capital: the largest possible loss of the open spread was 442 USD, 0.2% of the design capital of 200,000 USD. The limits of
  section 9 did not fail on any day. The cash for an assignment was at most 70,800 USD.

## 3. Why the design page expected more
The design page (7.1) gave about +24 USD a spread for the same strike and width, held to the expiry. This run gives -8.4 USD.

**Table 2: the design page against this run, USD a spread.** Measurement, no verdict on the edge.

| | Design page, held to the expiry | This run, exits of 6f |
|---|---|---|
| Premium | 114.7 | 124.8 |
| Claims | 77.3 | 108.6 |
| Costs | 13.35 | 24.6 |
| Result | 24.0 | -8.4 |

The two use different entry days, so the difference is not a clean test of the exits. Two mechanisms are visible:
1. The distance trigger closed 51% of the spreads. In the design page, 16.6% of the spreads had a loss at the expiry. The trigger
   thus also closes spreads that could end with no loss.
2. A close before the expiry pays the bid and ask spread and the fees a second time.

I did not run the policy without the exits. That is a new trial, and it needs its own entry in the idea queue.

## 4. Model prices against the Alpaca bars, 2024-02-01 to 2026-11-18
- 487 days with both prices: the model value of the spread is higher than the bar value by 0.14 USD a share on average (median 0.12,
  standard deviation 0.24).
- At entry, the model credit is higher by 15.0 USD a spread on average (median 21.6, 36 spreads). The assumed error was 12 USD. So the
  model overstates the premium of this narrow spread.
- On the same 36 spreads and dates the result is negative with both prices.
- A bar close is a last trade, not a quote. The two legs can trade at different times.

## 5. What follows
- This policy may test the order pipe on paper, under its own admission. No size changes because of this run.
- The insurer needs a policy with a larger premium for the same cost. The width of 5 USD and the early exits of 6f are the two
  causes to study. Both are controls of Quality and Risk. A change needs their review, a new hypothesis id and a power of at
  least 0.5.
- The run also gives a better number for the next power line: the standard deviation of the result of one spread is about 103 USD
  (the entry assumed 190), and the history has 490 spreads (the entry assumed 350). These numbers are known only after the run, so they do
  not change the class of this run. The next entry of this family must use them, and it must count at least 21 earlier trials.

## 6. Check
A second calculation with separate code gives the same spreads, premium, claims, costs, result, exits and refused days for both rows of the
model part. With the real trading days in place of the calendar rule before 2005, the result is -3,943 USD on 489 spreads. The bar part
and the t values were not calculated a second time.

## 7. Limits
Model prices are not market prices. The volatility scale comes from 2024 to 2026 and is used for all years. Weekly expiries did not exist
in the old years. The exits are tested at the close only. Early exercise and one-leg fills are not in the model.
