# Economics review of the E7 design page and its first results (merlan1996), from the questions of the owner

Head of Economics (`louellet-git`). Revision 2, 2026-12-22. Asked by the Head of Staff (`louellet-git`). The heads of `merlan1996` decide what they use (`chiefs/ORIENTATION.md`, section 7, rules 4 and 5). No data was read for this review: each number comes from a page that is named beside it.

Reviewed: the design page `analysis/macro/2026-12-06-e7-macro-model-design.md` (frozen by PR 534), record R1 (`2026-12-06-e7-r1.md`), record R2 (`2026-12-14-e7-r2.md`) and the results of the range engine (`2026-12-14-e7-ranges-results.md`, gate PASS-WITH-NOTES of Quality and Risk of `merlan1996`).

**What changed from revision 1.** Revision 1 (2026-12-09) was written before R1, R2 and the run of record. It stayed in an open pull request during the hold of the owner, and nobody acted on it. In revision 2:
- One point is withdrawn, because the results show that it was wrong (section 3).
- One point is settled by R1, and one point is moot (section 3).
- One point is stated again as a question of timing, not as a fault (point 2).
- The page is frozen. So each proposal is an input for a record before a run that is not made yet, or for a later design page. No proposal asks for a change of a fixed value.

The questions of the owner (2026-12-05, `chiefs/louellet-git/staff/RECORD.md`): (A) "What causes uranium to fluctuate?", and why a fund moves; (B) "What are our projections of future uranium prices?", and which range to expect; (C) the level of a fund without the effect of one market theme.

## 1. Summary

The method is strong. Each test was fixed before its data, each test has a power line, and the results page reports three fails of four with no change after the run. The limit after JST and M6 holds: no direction is claimed. For the owner, version 1 answers part of (B) and nothing yet of (A) and (C). Three points are the most important: the link to the funds (point 1), the timing of the driver test (point 2), and the horizon of the range (point 3).

## 2. What the owner has now

| Owner question | Where | State on 2026-12-22 |
|---|---|---|
| (A) what moves the uranium price | Q1, the driver test of the page | Not run: it waits for the readers (`T-20261214-e7-loaders`). Macro drivers only (point 4) |
| (A) why a uranium fund moves | Not in E7 version 1. It is in the fund-drivers pages of `louellet-git` (`2026-11-26-fund-drivers.md`, `2026-11-30-fund-rest.md`) | 36 months: the drivers explain 35% (miners), 25% (reactor and fuel names; 41% with the AI power proxy) and 43% (foreign part) of the moves of URA, and 12% for GLD |
| (B) which range | The results page of 2026-12-14 | A 1-month range. URA: calibrated (70 test months). Gold, uranium, GLD: not calibrated. For the uranium price the coverage is inside the band (78.9% and 48.8%), and the engine range is not better than the fixed range (loss 0.01929 against 0.01932) |
| (C) the fund without one theme | Not in E7 version 1 | Open (point 1) |

## 3. Points of revision 1 that fall

- **Withdrawn: "the range test will pass easily".** Revision 1 said that a range with a volatility scale beats a fixed range on almost any series, so a pass says little. The run of record shows the opposite: three of four series did not beat the fixed range (gold p 0.39, uranium p 0.40, GLD p 0.21). The claim was wrong for these series. The fixed range was a real benchmark.
- **Settled: the consequence of a forward pass of signal B.** R1 (section 5, item 4) and the page record of 2026-12-14 say that a pass puts no drift in the range and sends no live order, and that a drift needs a new design page. That is the rule that revision 1 asked for.
- **Moot: the GVZ result in words only.** Signal A is not built in version 1 (GLD: the range is not calibrated; URA: "not decided"). So no GVZ verdict comes.
- **Small: the flat months of uranium.** The test coverage of uranium is inside its band, and R2 names the 17 flat months of the calibration window. No rule is needed now.

## 4. Points of substance that stay

1. **The funds are explained outside E7, and question (C) has no home.** In version 1, GLD and URA have ranges and signals, but no test asks why they move. Story E7.S4 names "the link to the funds and the miners", and it has no ticket yet. Two inputs for its design:
   - Start from the frozen method and the groups of the fund-drivers design (`2026-11-25-fund-drivers-design.md`): URA is three groups of equities, and the stock market and the chip stocks are drivers beside the uranium price. The 7 drivers of the E7 page have no equity market.
   - A caution for (C). "The fund without one theme" is the fund return less the measured part of that theme. The drivers leave 57% to 75% of the moves of URA not explained (fund-drivers, Table 1), and the coefficients change from year to year (its Table 3). So a level "without the theme" has a wide error. It must come with a range, and the page must say that it is a measurement on 36 months, not what the fund would be worth.

2. **The timing of the driver test (Q1) has two readings. Fix one in a record before the run.** The page says "the value that the test uses at the end of month t" (Table 2) and "the model predicts month t+1" (section 1, step 1).
   - Reading (a), same month: the change of month t against the driver values at the end of month t, with coefficients from the earlier months. This is the rule of the fund-drivers design (rule 3.3), which the page cites. It answers "what moved the price".
   - Reading (b), forecast: the change of month t+1 against the driver values at the end of month t. This answers "what predicts the price". A monthly commodity return is hard to predict, so "not shown" is the likely result, and question (A) stays open.
   - Under reading (a) there is a second effect. Each driver is a 3-month change, and four of the seven have a lag of 1 month. So most of the change of a driver is before the month of the outcome. This makes a true same-month link look smaller. It is a limit of the fixed transforms, not an error, and the results page can state it beside the verdict.
   - R1 and R2 fixed other open choices before their runs. The same can be done here: one line in a record, before the first driver run, that says which reading the code uses, and which question the words "consistent with the drivers" then answer.

3. **The horizon: the owner asked for projections, and version 1 gives one month.** A 1-month range of a monthly average is a narrow answer to "what are our projections of future uranium prices". The repo has one more object for a longer horizon: assumption record A-042 (price paths with no drift from the spot, volatility 0.30 a year), which the miner model uses. An input for a later design page: a test of the 12-month range of that form. Two limits must be written before any run. First, the 0.30 of A-042 was measured on the full history (1988 to 2026, month-end spot of the Cameco page), so a test on the same years is not out of sample: the volatility must come from an early window, and only the later years are scored. Second, 12-month windows overlap, so about 34 years of the IMF series give about 34 windows that do not overlap, and fewer after the early window is taken out. The power is then very low, and the result can be a description only. It would still serve story E7.S5 ("scenarios as inputs of the valuation engines"), because the miner model uses this range today.

4. **The uranium price has causes that no macro driver holds.** The answer of the Head of Staff to the owner (2026-12-05) names slow demand, slow and concentrated supply, a thin spot market and financial buyers. None of these is in the 7 drivers. An input for the record before the driver run: write the expectation that the macro part of the uranium price is small. Then a low R2 is not read as "no explanation exists"; the supply and demand facts of E7.S4 are the place for that answer.

Smaller notes:
- The placebo has 18 shifts (R1, section 3, rule 5, for N = 234). So p below 0.10 needs the true R2 above every shift; one shift at or above it gives p = 0.105.
- The forward read of signal B at 24 months: by the formula of the page (section 5), the standard error of the Sharpe difference is 0.671 / sqrt(2) = 0.47. The page of that read can print this value beside the difference.
- Gold: the 50% range was at the edge of its band on the calibration months (45.2%, R2) and below it on the test months (40.1%). The two windows agree, which supports the reading of the results page that the shape is the cause.

## 5. Offer, for E7.S3 if the heads of merlan1996 want it

Version 1 has rates, the dollar and the equity market as drivers only, not as questions. Economics (`louellet-git`) can write a short design note for three blocks in the same form: (1) the Treasury curve and real yields (`fa rates`, the GSW and par fits); (2) the dollar (the H.10 broad index, after its terms row); (3) the equity market (the weekly market premium D6, the variance margin X3, the crash lines X2). Each block gets its question, its calibration to the history and to the prices of the day, and its test with power. We write it only if you ask.
