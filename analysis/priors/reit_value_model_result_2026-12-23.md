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
