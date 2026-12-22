# The low-noise test of the option insurer: FAIL

Head of Quant Research (louellet-git), 2026-12-22. Gate of Quality and Risk on this page: PASS, 2026-12-22 (PR 590). Ticket `T-20261222-insurer-hedged-entry`.
Hypothesis file: `trading/hypotheses/insurer-put-spread-hedged-v1.toml` (trial 22 of its family).

**Answer first.** The test fails. After its share of the SPY move, after costs and after the measured error of the model credit, one SPY
put credit spread of 37 USD width gave -23.9 USD (standard error 11.49). The target was +44.7 USD, the smallest result that pays for the capital
and the work. **We have no evidence that the premium of the insurer is a source of income of its own.** The insurer stays a test of the
order pipe.

## 1. The run
- Command: `fa trade insurer blind --run`. One run, 2026-12-22, after the merge of PR 584. Code and hypothesis commit `72fd79fa`.
  Store commit: `ca852649`. Output as it is: `data/insurer-put-spread-hedged-v1/run-of-record.txt`.
- The verdict text, the credit cut, the sample and the target were on main before the run. No value changed after it.

## 2. The verdict
**Table 1: USD a spread at a SPY price of 730.20. Model prices, 1,425 spreads in 1,764 weeks, 1993 to 2026.**

| Step | Value |
|---|---|
| Result of the spread after costs | 162.7 |
| Less the share of SPY above cash (the same daily risk held in SPY) | 95.0 |
| Less the credit cut (model credit above the traded prices, 81 weeks of 2024 to 2026) | 91.5 |
| **M, the result that counts** (from values that are not rounded) | **-23.9** |
| Standard error of M | 11.49 |
| M / standard error (a PASS needs 3.05 or more) | -2.08 |
| Target (a PASS needs M at or above it) | 44.7 |

Both conditions of a PASS fail. The usual 95% range of M is -46.4 to -1.4 USD. The range at the limit of 22 trials (3.05) is -58.9 to +11.1 USD.
The target is above both ranges, 6.0 standard errors from M. So this is not a result of low power: under the assumptions of the test, a premium of the size of the
target is not there. The most important assumptions are that the cut of 2024 to 2026 holds for all years and that the bar closes are fair prices of the spread.
The z of -2.08 is not significant at the level of 22 trials in either direction, so it is not evidence of a premium below 0.

## 3. What the result depends on
**The credit cut decides the verdict.** Without it the result is 67.6 USD a spread, more than 7 standard errors above 0, and above the target. A model
price with no measured error would thus give a false PASS. The cut that gives M = 44.7 is 22.9 USD. The measured cut is 91.5 USD, 10 of its own standard
errors higher.

Limits, all written before the run:
- The cut comes from 2024 to 2026 and is used for all years. We cannot test it for the years before.
- 66 of the 147 weeks have no pair of bars, and the two closes of a pair can have different times. A bar is a last trade, not a quote.
- The premium before 2024 is a model premium with a constant skew.
- The cut is on the credit at entry only. A constant skew can price the cost to close too low in a fall. This helps a PASS, so it does not weaken a FAIL.

## 4. Information, with no weight in the verdict
| Group | Spreads | M |
|---|---|---|
| Entries of 1993 to 2003 | 472 | -36.0 |
| Entries of 2004 to 2014 | 459 | -15.9 |
| Entries of 2015 to 2026 | 494 | -19.7 |
| Closed before the last trading day before the expiry | 106 | -257.8 |

- M is below 0 in each of the three periods.
- The spreads with an early exit are the ones that went deep into the money. The group is made by the outcome, so its M is not evidence against the exit rule.
- The hedge would cost 0.9 USD a spread at 0.01 USD a share of SPY.

## 5. What follows
- The row in `trading/hypotheses/QUEUE.md` is `verdict`. No width, sample, hedge, cut or period is changed to get a different answer.
- A paper run of the insurer tests orders and controls. No page and no report calls its result income.
- If the insurer goes on as a line of the firm is a decision of the Head of Staff. This page gives the evidence for it.
