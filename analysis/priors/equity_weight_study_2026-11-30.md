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
| (a) Fixed point | `ew_fixed_point=1` | w = E(w) / (E(w) + D), E(w) = the model's own equity value at the means; from w = 1, half steps until the change is below 1e-6; a step with no positive E goes toward 0.2. No positive E at the end point, or no convergence in 60 steps: no value (a refusal) | The capital structure of the model is the value that the model gives; the usual way out of the circularity of a DCF |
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
| (a) Fixed point | +0.05% (-9.7% / +14.3%), 401 companies with a value above 0 in both | 3.07% | 0.563 | - | 0 (28 refusals) |
| (b) One weight | -0.6% (-19.9% / +9.1%) | 2.88% | 0.552 | 41 | 31 |
| (c) Weight 1 | -9.8% (-31.1% / +0.0%) | 2.56% | 0.507 | 42 | 32 |

- The point-in-time test of revenue and free cash flow does not change for any candidate (the test has no price, so
  the weight is not in it): revenue coverage 87.8% / 85.2% / 87.9%, free cash flow 77.6% / 77.8% / 78.0% at T+1 to T+3.
- A company with a negative or very small model value (the gate of 2026-11-30): with negative flows, a lower weight
  makes the value more negative (AMZN -32.6 to -78.5 at the floor; COIN and DDOG went from a small positive value to
  below 0), so a value at the floor 0.2 with no positive equity has no meaning. Rule (a) now gives NO VALUE there (a
  refusal "no fixed point of the equity weight"): 28 of 431 companies on 2026-11-20 (for example NEE, AMZN, D, AXON,
  COIN, DDOG; under the old rule their values were at or below 0, or near 0). They stay in the median of the list
  (their value at each trial premium is computed, 0 while the equity is not positive), so the list premium stays
  3.07%. Three companies have a positive equity but E / (E + D) below 0.2 (EIX, ILMN, PPL: a small model equity
  against a large gross debt); they get the floor 0.2 with a note. (b) and (c) give a value to each such company, and
  the counts at or below 0 grow (31, 32).
- Where the change falls (the gate, by the new weight): 0.2 to 0.5 (14 companies) value median +39%, P50 -14.5%; 0.5
  to 0.7 (40) +11%; above 0.85 about 0. The largest moves are leveraged or loss-making companies (BX, COHR, NCLH -41%,
  CHTR -36%, WYNN -30%). The median of 0.05% hides them. On all 431 companies with a value under the old rule, the
  median is +0.08% (P10 -10.3%, P90 +17.2%).
- In `fa dcf implied`, the premium search contains the fixed point, so the weight follows the trial premium.
- Run time: (a) builds each model until the weight is fixed; `fa dcf implied` on the list: searches 41 s against 3 s,
  models 0.54 s against 0.27 s. `fa dcf price` stays near one minute. `fa dcf pit` is not changed (it has no price).

**Table 3: The 28 companies with no value under rule (a) on 2026-11-20, and their value at the means under the old
rule (US$ a share).**
See: all had a value at or below 0 under the old rule, except COIN and DDOG (a small positive value). A screen shows
them as refusals ("no fixed point of the equity weight").

| | | | | | | |
|---|---|---|---|---|---|---|
| AEE -142.94 | AMZN -32.59 | APD -23.78 | ATO -37.88 | AWK -109.96 | AXON -97.22 | CEG -38.96 |
| CMS -51.30 | CNP -65.77 | COIN 0.69 | D -57.00 | DDOG 5.74 | EVRG -41.71 | EXC -30.51 |
| HOOD -5.45 | INTC -3.40 | LITE -17.47 | LNT -110.40 | NEE -151.61 | NI -53.01 | OKTA -13.04 |
| PCG -45.83 | PNW -189.84 | RDDT -21.60 | SRE -44.79 | TTWO -21.50 | TWLO -30.49 | XEL -24.14 |

Their classes (Fama-French 12 sector and SIC industry of the cache, today's code):
- Utilities, 15: electric (CEG, CNP, D, NEE, PNW), electric and other (AEE, CMS, EVRG, EXC, LNT, NI, PCG, XEL), gas
  (ATO, SRE), water (AWK). A regulated utility earns on its rate base and funds a large planned spending with debt, so
  its free cash flow is negative for years; the cash-flow model does not fit this class.
- Software and internet, 6: DDOG, OKTA, TTWO, TWLO (prepackaged software), RDDT (data processing), and LITE
  (communications equipment); INTC (semiconductors) is the seventh technology name. Low or negative free cash flow
  now, with the value in later years.
- Finance, 2: COIN (finance services), HOOD (brokers): a broker or an exchange is not a cash-flow firm.
- Other, 4: AMZN (retail by mail order: a large spending program), AXON (ordnance), APD (industrial chemicals: a large
  spending program).
Story E3.S1 (models for the classes that the cash-flow model does not fit) is where they get a value. That is a limit
of the model for those companies, not of the weight rule.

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
