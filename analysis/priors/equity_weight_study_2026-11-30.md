# Study of the equity weight of the automatic model (2026-11-30)

Ticket `T-20261130-equity-weight-study` (story E3.S6). Skill `assumption-study`. The automatic model is a screen, not a
reviewed valuation.

**Question.** The cost of capital weights the cost of equity by E / (E + D), with E = the close x the shares. So the
close of a stock sets a part of its own value. Which rule for the weight is free of the price of the stock, and what
does it change?

**Rule of the study.** The price measures and ranks. No input is set from the price of the stock (section 6 of
`docs/QUALITY-STANDARDS.md`). Each candidate has a reason that does not use that price.

**Data and commands.** Data store fa-data 48f0b33 (the daily update of 2026-11-30); the S&P 500 list
(`rust/mapcheck/universe/sp500.txt`); date 2026-11-20 (the last close of the store); engine: branch
`claude/equity-weight-study` (main c6c4471 with the two rules below). Value at the means: `fa dcf implied ... --price-date
2026-11-20 [--prices FILE] [--rules K=V] --out FILE`. Screen and point-in-time test: `fa dcf assumptions --effect K=V
--tickers-file rust/mapcheck/universe/sp500.txt --cache <store> --as-of 2026-11-20` (seed 7, 4000 and 2000 paths). The
scratch scripts that read the CSV files are not in the repository.

## 1. The candidates

| Candidate | `--rules` | The weight | Its reason (no price of the stock) |
|---|---|---|---|
| (d) Base, the rule of today | (none) | close x shares against the gross debt, cut to 0.2 to 1.0 | - (it uses the price) |
| (a) Fixed point | `ew_fixed_point=1` | w = E(w) / (E(w) + D), E(w) = the model's own equity value at the means; from w = 1, half steps until the change is below 1e-6; E at or below 0 gives 0.2 | The capital structure of the model is the value that the model gives; the usual way out of the circularity of a DCF |
| (b) One weight for all | `ew_value=0.879` | 0.879 for each company | The median weight of the S&P 500 on 2026-11-20 (520 companies; P25 0.782, P75 0.971): the prices of the other companies, one number |
| (c) Weight 1 | `equity_weight_one=1` | 1.0 | The cost of equity for the whole company |

## 2. Evidence

**Table 1: The value of a company when its own close moves (one third, the close, three times).**

| Candidate | IBM, value at the means (US$) | S&P 500: median change at x3 / at x1/3 (P10 / P90) |
|---|---|---|
| (d) Base | 232.94 / 174.98 / 151.13 | -6.5% (-21.1%) / +16.7% (+43.2%); 246 and 315 of 403 companies move more than 5% |
| (a) Fixed point | 182.58 / 182.58 / 182.58 | 0 (the price does not enter; the test of the code) |
| (b) One weight | 155.94 / 155.94 / 155.94 | 0 |
| (c) Weight 1 | 138.13 / 138.13 / 138.13 | 0 |

**Table 2: The level of the list (2026-11-20).**

| Candidate | Value at the means against (d): median (P10 / P90) | Premium for a median value / price of 1 | Screen: median P50 / price | P50 at or below 0 | Value at the means at or below 0 |
|---|---|---|---|---|---|
| (d) Base | - | 3.07% | 0.548 | 36 | 28 |
| (a) Fixed point | +0.0% (-9.7% / +14.3%) | 3.07% | 0.563 | 35 | 28 |
| (b) One weight | -0.6% (-19.9% / +9.1%) | 2.88% | 0.552 | 41 | 31 |
| (c) Weight 1 | -9.8% (-31.1% / +0.0%) | 2.56% | 0.507 | 42 | 32 |

- The point-in-time test of revenue and free cash flow does not change for any candidate (the test has no price, so
  the weight is not in it): revenue coverage 87.8% / 85.2% / 87.9%, free cash flow 77.6% / 77.8% / 78.0% at T+1 to T+3.
- A company with a negative or very small model value: (a) takes the floor 0.2 (its model equity is not positive), the
  lowest cost of capital of the rule; the count at or below 0 does not grow (28). (b) and (c) give such a company the
  same weight as the others, and the counts grow (31, 32).
- Run time: (a) builds each model until the weight is fixed; `fa dcf implied` on the list: searches 41 s against 3 s,
  models 0.54 s against 0.27 s. `fa dcf price` stays near one minute. `fa dcf pit` is not changed (it has no price).

## 3. Decision of this head (the reason does not use the price)

(a), the fixed point, as the default. It removes the price of the stock from both of its values (Table 1), it keeps
the level of the list (median change 0.0%, the same list premium), and it keeps the leverage of each company, which
(b) and (c) remove. (b) depends on the prices of one date and gives the same weight to a company with no debt and to
a company with much debt. (c) removes the debt from the cost of capital and lowers the values by a median of 9.8%. The
gate of Quality and Risk decides on the change (record A-039).

## 4. What stays open

- The floor 0.2 of the weight and the cut at 1.0 are old conventions of the rule (A-020); the fixed point keeps them.
- The fixed point uses the value at the means; the paths keep that one weight (the weight is not drawn).
- After the change, the IBM page of the two values is made again (`analysis/IBM/price_check_2026-11-20.md`).
