# Result: the point-in-time tests of the bank value model (version 1)

2026-12-22, Head of Fundamental Research. Ticket `T-20261119-evaluator-bank`. Design: `bank_value_model_design_2026-12-22.md`.

**Result: B3 FAIL and B4 FAIL. The model is a labelled screen, not for a decision, and it is off by default.**

## How the test ran
- One run: `fa dcf pit --template bank --paths 2000 --seed 7`, engine commit d0af8cd0, store 385e6c48e.
- The full output, not changed: `bank_pit_2026-12-22.txt`.
- Amendment 1 of the design came after the read of the code and before the run. Quality and Risk accepted it before the run. The
  head had seen the counts, the class numbers of today and the values of JPM and PNFP, and no score.

## B3: is the real value in the range P10 to P90 in 75% to 85% of the cases, with 5% to 15% in each tail?
Each of the 12 cells must pass. None passes.

| Cut | Quantity | Year | Tests | Below P10 | Inside | Above P90 | Result |
|---|---|---|---|---|---|---|---|
| 2017 | ROE | T+1 | 210 | 1.4% | 83.8% | 14.8% | FAIL |
| 2017 | ROE | T+2 | 210 | 1.4% | 85.2% | 13.3% | FAIL |
| 2017 | ROE | T+3 | 210 | 1.4% | 81.9% | 16.7% | FAIL |
| 2017 | `B*` | T+1 | 210 | 19.0% | 65.7% | 15.2% | FAIL |
| 2017 | `B*` | T+2 | 210 | 23.8% | 59.5% | 16.7% | FAIL |
| 2017 | `B*` | T+3 | 209 | 27.8% | 52.2% | 20.1% | FAIL |
| 2020 | ROE | T+1 | 108 | 0.9% | 79.6% | 19.4% | FAIL |
| 2020 | ROE | T+2 | 108 | 1.9% | 83.3% | 14.8% | FAIL |
| 2020 | ROE | T+3 | 108 | 1.9% | 77.8% | 20.4% | FAIL |
| 2020 | `B*` | T+1 | 108 | 32.4% | 51.9% | 15.7% | FAIL |
| 2020 | `B*` | T+2 | 108 | 38.9% | 45.4% | 15.7% | FAIL |
| 2020 | `B*` | T+3 | 107 | 30.8% | 45.8% | 23.4% | FAIL |

`B*` is the common equity without share issues, as a ratio to the equity of the base year.

## B4: is the median ROE of the model better than two simple rules, at both cuts?
Mean absolute error in points, mean of T+1 to T+3:

| Cut | Company-years | Model | Last ROE | Class median | Result |
|---|---|---|---|---|---|
| 2017 | 630 | 3.42 | 3.37 | 3.86 | FAIL |
| 2020 | 324 | 4.07 | 4.20 | 4.56 | PASS |

## What the result says
1. **The ROE band is too low, and with that shift it is probably also too wide.** The real ROE is below the model median in only 21% to 29% of the cases.
   A correct model has 50%. A band of the correct width with this shift would have about 71% inside (normal distribution, all cells
   together). The run has 82%, so the band is probably too wide. A value from the model is thus probably too low for these banks. A second possible cause is the survivor bias of the class:
   the banks that failed are not in the test. The run does not separate the two causes.
2. **The equity band is too narrow.** Both tails are too heavy, and the lower tail more. The model draws `x` with the same
   distribution each year, and it does not know that all banks lose together in one year. The rate rise of 2022 is a probable cause;
   the run has no table by year, so this is not measured.
3. **The model does not predict the ROE better than "the last ROE stays"** at the cut 2017 (0.05 points worse), and it is 0.13 points
   better at the cut 2020. The company-years of one year move together, so neither difference shows skill.
4. **One bank does not make the result.** Without FCNCA 2023 (information, no pass rule) no `B*` cell comes near 75%
   inside, and the share of the ROE below P10 stays at 0.9% to 1.9%.

5. **The set uses data of today.** The SIC code and the class list are those of today, also at a past cut, as for the survivor bias of point 1.

## What we do
- The model goes on main as a labelled screen, off by default (`--rules bank_model=1`). A failed model does not enter the list premium.
- No number of version 1 changes after this run.
- Conditions of Quality and Risk (gate of 2026-12-22, PASS as a labelled screen, off by default): no page, list, premium or sleeve uses
  `bank_model=1` until a version 2 passes its own tests at the gate.
- A version 2 needs a new design, and new company-years or a new cut: the company-years of the cuts 2017 and 2020 are now seen, so a test on
  them is not out of sample. It takes the comprehensive income of the noncontrolling interests from its own tag first. Two points for it: the level of the long-run
  ROE, and a shock of the equity that all banks have together. The head does not start it without a ticket.
