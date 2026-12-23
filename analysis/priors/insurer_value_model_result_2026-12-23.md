# Insurer value model: the result of the test (2026-12-23)

Head of Fundamental Research. Ticket `T-20261121-insurer-value-model`. Design: `insurer_value_model_design_2026-12-23.md`. Simulation of record: `insurer_value_model_simulation_2026-12-23.txt`.

## 1. How to read the score (written before the score)

- **A fail is weak evidence against the model.** At the limits of the test, a correct model passes in 65.2% of the simulations. So about 1 of 3 correct models fails. If the common part of a year is 2 times
  the estimate, a correct model passes in only 39.0%.
- **A pass tells the four wrong models apart.** A band 1.5 times too wide or too narrow, or a median 0.3 standard deviations too high or too low, passes in 0.0% to 0.3% of the simulations.
- **WEAK EVIDENCE in each case:** P1 and P2 have one common draw for each year; P3 and P4 use windows of 3 years that overlap (about 3 independent periods); the lists hold the names of today.
- P2 and P4 use equity without AOCI. They cannot show the loss of a rate rise. This is the largest risk of an insurer.
- Runs of the simulation: 4 started, 3 complete. One run stopped at 02:03 UTC with an error, before a simulation, and made no output. Two complete runs used the cuts from 2014 and are not used.
- One score run, with the program of the simulation of record. No code change between the two.
