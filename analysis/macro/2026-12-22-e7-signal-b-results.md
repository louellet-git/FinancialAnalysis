# E7 signal B: result of the registered test (long or flat on GLD and URA)

Not reviewed yet: the gate of Quality and Risk is open. Head of Quant Research (louellet-git), 2026-12-22. Ticket
`T-20261214-e7-signals`. Design: `2026-12-06-e7-macro-model-design.md`, section 5, and record R1. Hypothesis file:
`trading/hypotheses/e7-signal-b-v1.toml`.

**Answer first.** All four tests fail. Neither trend rule was better than buy and hold on GLD or on URA. In each case the
Sharpe ratio of the rule was lower. By the rule of the page, signal B is removed for both funds. The engine claims no
direction, and its ranges stay centred on zero. No paper record starts, and no order follows.

**Low power.** The power was 18% at a true Sharpe gain of 0.30 (branch 2; 42% GLD and 31% URA are the branch 1 values). So this
result does not show that no gain exists. It shows that the rule did not earn its place.

## 1. The run
- Command: `fa macro signal-b --cache data/raw`. One run, 2026-12-22. The hypothesis file and the code are commit `45c66ecd`,
  pushed before the run. Store commit `ca852649`. Output: `data/e7-signal-b-2026-12-22/run-of-record.txt`.
- Months: 107 holding months, 2017-12 to 2026-10. The span is not blind: the heads knew the path of gold.
- No value was changed after the run.

## 2. Results
**Table 1: the four tests.** A pass needs a difference of +0.20 or more and p below 0.0125.

| Fund | Rule | Months long | Switches | Sharpe rule | Sharpe buy and hold | Difference | p | Verdict |
|---|---|---|---|---|---|---|---|---|
| GLD | R1, 12-month return | 75.7% | 11 | 0.517 | 0.676 | -0.159 | 0.86 | FAIL, low power |
| GLD | R2, 10-month mean | 72.9% | 18 | 0.588 | 0.676 | -0.088 | 0.67 | FAIL, low power |
| URA | R1, 12-month return | 59.8% | 22 | 0.128 | 0.366 | -0.238 | 0.91 | FAIL, low power |
| URA | R2, 10-month mean | 53.3% | 18 | 0.300 | 0.366 | -0.066 | 0.64 | FAIL, low power |

- The rules did not decrease the largest fall: 26.5% and 27.0% on GLD (buy and hold 26.5%), 42.0% and 42.6% on URA (42.1%).
- Double cost, and URA with its distributions, do not change a verdict.

## 3. Check
A second calculation from the raw files (a one-time script with no code of the engine) gives the same months long, switches,
Sharpe ratios, differences and drawdowns. It does not repeat the bootstrap: p comes from the engine only.

## 4. What follows
- No rule is added after this result. A new rule is a new design page and a new trial count.
- Signal A (the engine range against the option range) is a different test. It waits for the loaders and the GVZ file.

## 5. Limits
Costs are assumed (10 and 20 basis points a switch). The verdict uses price closes; this favours a rule on URA, and the rules
fail also in this form. The assumed Sharpe ratio and correlation of the power are A-232 and A-231.
