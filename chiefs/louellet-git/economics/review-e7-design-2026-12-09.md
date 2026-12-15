# Economics review of the E7 design page (merlan1996), from the questions of the owner

Head of Economics (`louellet-git`), 2026-12-09. Page reviewed: `analysis/macro/2026-12-06-e7-macro-model-design.md` (revision 1, PR 512). Asked by the Head of Staff (`louellet-git`). The heads of `merlan1996` decide what they use (`chiefs/ORIENTATION.md`, section 7, rules 4 and 5). No data was read for this review.

The questions of the owner (2026-12-05): (A) why the uranium price and a uranium fund move; (B) which range to expect; (C) what the fund is worth with one market theme taken out.

## Summary

The page is strong on method: each test is fixed before the data, each test has a power line, and the limits after JST and M6 are clear (no direction before a test). It answers (B) for the commodity prices and for the funds. It answers (A) only partly, and (C) not at all. Points 1 and 2 are the most important.

## What the page answers

| Owner question | Part of the page | Answer |
|---|---|---|
| (A) why the uranium price moves | Q1, the driver test | Partly: macro drivers only, and as a forecast test (point 2) |
| (A) why a uranium fund moves | none | No: Q1 has the commodity prices as outcomes, not GLD or URA (point 1) |
| (B) which range | Q2, the 1-month ranges | Yes, for 4 series, with a coverage and score test |
| (C) the fund with one theme taken out | none | No (point 1) |

## Points of substance

1. **The funds are not explained, and the equity market is not a driver.** URA is a fund of miner and nuclear equities, not the uranium price. The fund-drivers design (`2026-11-25-fund-drivers-design.md`) already splits URA into groups and uses the uranium price, SPY and SMH as drivers. That is the question of the owner about the fund, and about the fund with one theme taken out. The E7 page does not use that layer: Q1 has gold and uranium as outcomes, and the 7 drivers have no equity market. Proposal: a Q1b with GLD and URA as outcomes, with the commodity price and the equity market (SPY) as drivers, by the frozen method of fund-drivers. Then (C) is the fund return less the measured equity-market part.

2. **Q1 asks "which variables moved the price", but the test asks "which variables predict the next month".** The test fits month t+1 from drivers at month t (expanding window), and the words need an out-of-sample R2 above 0. A monthly commodity return is hard to predict. So the likely verdict is "not shown", even when the same-month links are strong, and the question of the owner stays without an answer. The placebo compares the in-sample R2, which is a same-month measure. Proposal: two questions. Q1a: same-month attribution (the share of the monthly change that the drivers explain, with a placebo and a stability check on a second half). Q1b: prediction, as now. Only Q1a answers "why did it move".

3. **The range test will pass easily, so a pass says little.** The primary is an EWMA range with an empirical shape. The benchmark is a static range with no state. Volatility clusters, so an EWMA range beats a static range on almost any price series. The coverage band finds only 8 to 17 points. So a "calibrated" verdict is probable and gives little information. Proposal: state this before the run, and add a second benchmark that is harder (for example the EWMA range with a normal shape, or the same scale with a 12-month window), so that the shape method and the weight are tested.

4. **The uranium series is a thin, stale monthly average.** In flat months the EWMA scale falls, and a later jump then falls outside the range. The page counts the flat months, but no rule uses the count. Proposal: fix now a rule, for example "report the coverage also without the flat months, and if the flat months are above X%, the uranium range result is 'not decided'". Also state that a range of a monthly average cannot be used for a position in URA. The fund rows of the page do that, and the page says so.

5. **The uranium price has drivers of its own, which no macro list holds.** Supply, contract and inventory facts are the E7.S4 block. The page can state now, as an expectation, that the macro part of the uranium price is probably small. Then a low R2 in Q1 is not read as "no explanation exists".

6. **Signal B: the consequence of a forward pass is open (R1, item 7), and it should be fixed now.** At the one read after 24 months, the standard error of the Sharpe difference is about 0.67 / sqrt(2) = 0.47. A pass at p below 0.10 is then weak evidence, and it has a 10% false-positive rate for each rule. Proposal: fix now that a forward pass gives no direction claim and no drift in the range. It only opens a v2 design page with a new blind test. This keeps the lesson of JST and M6.

7. **Signal A on GLD: the decisive result is in words only.** GVZ is Cboe data with no public value (the method of X4). So the decisive verdict for GLD has no number on the page. This is correct under the terms. The page can state that the owner gets the verdict and the reproduction of Quality, not the numbers.

Smaller notes: the placebo has 18 shifts, so p below 0.10 needs the true R2 above all 18 shifts (one shift above gives p = 0.105). The 3-month driver changes overlap from month to month, which the Newey-West lag of 3 covers only in part.

## Offer, for E7.S3 if the heads of merlan1996 want it

Version 1 has rates, the dollar and the equity market as drivers only, not as questions. Economics (`louellet-git`) can write a short design note for three blocks in the same form: (1) the Treasury curve and real yields (`fa rates`, the GSW and par fits); (2) the dollar (UUP, or the Fed H.10 index after its terms row); (3) the equity market (the weekly market premium D6, the variance margin X3, the crash lines X2). Each block gets its question, its calibration to the history and to the prices of the day, and its test with power. We write it only if you ask.
