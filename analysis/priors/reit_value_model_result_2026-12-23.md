# Result: the test of the REIT value model

2026-12-23, Head of Fundamental Research. Ticket `T-20261119-evaluator-reit`. Design: `reit_value_model_design_2026-12-23.md` (section 9 wins).

## 1. How to read the score (written before the score)

- **The test ran three times as a simulation, and one time only as a score.** Run 1 gave a correct model 95.1%: too good, because the true world did not keep the bad years together. Section 9 of the design changed that rule before run 2.
  Run 2 has the new rule: `reit_value_model_simulation_run2_2026-12-23.txt`.
  Run 3 is the record: `reit_value_model_simulation_run3_2026-12-23.txt`. The program of run 2 was built before the commit, and a new build of the commit had a different SHA-256. So the simulation ran again from the committed build.
  Each number of run 3 is equal to run 2.
- **A fail is weak evidence against the model.** A correct model passes in 55.5% of the simulations. So 4 or 5 of 10 correct models fail. With common shocks 2 times as large, a correct model passes in only 29.2%.
- **A pass is better evidence, but only against the wrong models of the simulation.** The best wrong model (median 0.3 standard deviations too high) passes in 3.4%. A pass does not show a gain against the market.
- **The true world is a little better than the band of the model.** The blocks of 3 years use 2009 less frequently than 2011 to 2013. The mean common shock is about -0.1% for each year in the true world and about -1.8% in the band.
  So a correct model has 11% to 12% above P90 and 45% to 46% below P50, not 10% and 50%. The limits did not change for this.
- **The true model has the numbers of 2009 to 2015.** They hold one property crash. 2020 (the virus) and 2022 (the rise of the interest rates) are in the test years and not in the true model.
- **P1 and P2 are one test in the simulation, and P3 and P4 also,** because the true dividend is the payout x FFO. The real dividend can leave this rule. So a fail of P2 or P4 only is a fault of the payout rule.
- **Five names have no value** (CCI, SLG, DHC, GNL, NHP), because of the written tax rule. This is not a fail of the model.
- **If one cell or T4 fails, the model is a labelled screen, off by default, and there is no second try on these years.** If all pass, the design gives the use.

## 2. The result: FAIL, by one of the two accuracy tests

One score run, 2026-12-23 05:38:10 to 05:39:19 UTC, with the program of the record (run 3, SHA-256 99318c42...), store 385e6c48e. Full output: `reit_value_model_score_2026-12-23.txt`.

| Cell (limits: inside 75 to 85, tails 5 to 15, below P50 40 to 60) | Base years | Inside | Below P10 | Above P90 | Below P50 | Result |
|---|---|---|---|---|---|---|
| P1 FFO, 1 year | 580 | 82.1% | 10.0% | 7.9% | 56.2% | pass |
| P2 dividend, 1 year | 580 | 82.1% | 10.2% | 7.8% | 56.0% | pass |
| P3 FFO, 3 years | 426 | 84.5% | 9.6% | 5.9% | 55.9% | pass |
| P4 dividend, 3 years | 426 | 80.8% | 12.7% | 6.6% | 51.6% | pass |

| T4: median absolute error of the FFO ratio | Model | FFO stays | Own growth | Result |
|---|---|---|---|---|
| 1 year | 0.1049 | **0.1016** | 0.1146 | **FAIL** |
| 3 years | 0.2016 | 0.2296 | 0.2709 | pass |

**The consequence, written before the score:** the model is a labelled screen, not for a decision, off by default (`--rules reit_model=1`). There is no second try on these years.

## 3. What the numbers show (a description, written after the score)

- **The band passes.** This is the first evaluator of the three financial classes (bank, insurer, REIT) with a pass in all coverage cells. It is weak evidence: about 9 separate years, and about 3 separate periods of 3 years.
- **The middle of the band is a little too high.** In P1, 56% of the real values are below P50. The class growth has a mean of 4% to 6% for each year, and "FFO stays" was nearer to the real value in one year. The margin is small (0.1049 against 0.1016), but the rule has no tolerance.
- **The pass is not equal for all groups.** Hotels: 50.0% inside for FFO and 22.2% for the dividend in 3 years (18 base years). Offices: 68.5% inside for the dividend in 1 year. The others, 80% of the base years, have 84% to 86%. These groups are information rows with no pass rule.
- **The bad year:** for the cut of 2019 (the real year is 2020), 26.9% of the FFO values are below P10 and none is above P90.

## 4. What this means for use

- Do not use the value for a decision, for a list of names or in the list premium. For a hotel REIT, also the band is not usable.
- A version 2 needs a reason that does not come from this table, and new years for its test. A lower class growth or an own class for hotels are ideas from this table, so they are not blind.

## 5. Limits

The names are the lists of today (survivor bias). 12 base years with an FFO of 0 or less have no forecast and are not in the cells. Five names have no value today (section 1).

