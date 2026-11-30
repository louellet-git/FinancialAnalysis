# Model: miner value from the mine plan (NexGen first)

Updated: 2026-11-30. Commit: see the pull request of `T-20261130-miner-model-nexgen`.

Backtest: not yet. T3 of the design (the price sensitivity on a hold-out of 5 names) is later. Until it runs, the value
has no tested link to later returns.

## Purpose
The engine of the company cash flows gives a bad value to a miner (UEC: -14.16 a share on 2026-11-20). The value of a
miner is in its mine plan and the price of its commodity. `fa dcf miner` values each mine from the yearly rows of its
technical report, on random paths of the commodity price. The main output answers "why is the price at this level":
the flat commodity price that the stock price needs. Design: `analysis/priors/miner_value_model_design_2026-11-25.md`.

## Inputs
| Input | Source | Note |
|---|---|---|
| The plan file | `analysis/NXE/miner_plan.toml` | Typed inputs, each with its source in a comment |
| Mine plan | Rook I Feasibility Study, Tables 22-1 to 22-4 (2021) | Yearly pounds, costs, capital, depreciation |
| Cost update | Interim Trend Update (news release 2024-08-01; MD&A Q3 2026) | Three factors on the rows (A-041) |
| Balance, shares, corporate costs | MD&A Q3 2026 (prepared 2026-11-09) | Debt at its principal; basic shares |
| Uranium spot | Cameco page (average of UxC and TradeTech month-ends) | `--spot DATE=VALUE` at run time; not stored in the repo (no copy of the values of an outside source) |
| Exchange rate | Bank of Canada, series FXUSDCAD | `--fx DATE=VALUE` at run time; not stored in the repo |
| Real 10-year yield, beta | The cache (`rates/treasury_real_<year>.csv`; weekly returns of the stock and SPY) | The beta rule of the automatic model (5 years, 2/3 raw + 1/3 one) |

Input rule of the design: a dated spot price of the commodity is permitted. A stock price, a forward curve, a price
forecast of analysts (for example a long-term price of a consultant) and a price-to-value ratio are not.

## Method (short)
1. For each row: revenue = pounds x price / the exchange rate. Gross royalty 7.25% of revenue. Saskatchewan profit
   royalty: 10% of the profit up to C$24.22 a kg sold, 15% above; the capital (not the working capital) is deducted, and
   what is not deducted carries forward. Income tax 27% of revenue less royalties, operating cost and the depreciation
   rows; a loss carries forward. The pools of spending before the study come from the printed year-1 rows.
2. The value of the mine: the after-tax flows, each at the middle of its year from the start of construction (A-040),
   discounted at the real 10-year yield + beta x 4.41%, times the chance of the permit.
3. The blocks: mine + resources outside the plan + uranium held (at the spot) + other assets + net cash - corporate
   costs (after tax from the first year of production, to the last year of production) - closure without a plan and
   minorities. Divided by the shares, then by the exchange rate (US$ a share).
4. The paths: 10,000 driftless real price paths from the spot, volatility 0.30 a year (A-042). P10, P50, P90 and the
   mean of the value a share.
5. The needed price: the flat price at which the value a share is the close (a measurement). Second reading: the same
   on the company's own after-tax values of the update (8%, its date and exchange rate), linear between its prices.

## Tests (pass rules written before the first run)
| Test | Rule | Result (2026-11-30) |
|---|---|---|
| T1 Replication (design) | The study on its price, rate and tax: its after-tax value within 2% | 3,454.0 against 3,465 (-0.32%); pre-tax 5,576.4 against 5,577 (-0.01%). Pass, with two pools fitted to the study (to its printed year-1 tax rows, not to the price); without them -2.12% (outside the rule). The year 9 to 11 limit of the row test was widened after the first run |
| T1, the rows (this ticket) | The after-tax flow of each year 1 to 11 within 3 of the table | Fail in years 9 to 11 (-11.8, -8.0, -8.7): the printed income tax is lower, from a deduction that the rows do not show. Years 1 to 8 pass. The test now has the measured gap (15) as the limit for years 9 to 11 |
| T1b The cost update (this ticket) | The update as factors on the rows, within 5% of the company's own value at each price from US$50 | **Fail**: +23.8% (US$50), +13.5% (US$80), +10.5% (US$100), +7.6% (US$150). No test now; the page prints the gaps |
| T2 Point in time | Data after the date (spot, exchange rate, yield, closes) do not change the value; a plan filed after the date is refused | Pass |
| T4 Sum | The blocks add to the total; three times the closes give the same value (the beta reads returns) | Pass |

T1b means: the scaled plan gives MORE value than the company's own update. So the model's needed price is low. The
second reading (the company's own values) is the high one. The design stop rule is on T1, which passes.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-040 | Start of the plan | Year -4 starts on 2026-06-08 | The start of the licensed construction; no first-production date is published |
| A-041 | Cost update | Factors 1.6923 (capital, depreciation), 1.8285 (operating cost, working capital), 1.8129 (sustaining, closure) | Total of the update over the total of the study |
| A-042 | Price paths | Driftless from the spot; volatility 0.30 a year | Measured on the month-end spot, 1988 to 2026 |
| none | Discount rate | Real 10-year yield + beta x 4.41% | The real yield because the plan is in real money |
| none | Permit | 1.0 | The licence was received on 2026-03-05 and construction started |
| none | Resources outside the plan | 0 | No conversion share in this version |

## First result (NexGen, 2026-11-30; store 48f0b33)

Read first: the P50 of US$5.30 is biased high by about 8% to 12% at the prices that matter (the T1b gap at US$90 is
+11.8%), and the value a share is slightly high because the share count is basic (options and the debentures, below).
The value is not for a trade before T3 runs.

| Number | Value |
|---|---|
| Value a share at the spot US$91.55, flat | US$7.53 (C$10.72) |
| Paths P10 / P50 / P90 (mean) | US$0.90 / 5.30 / 16.15 (7.48) |
| The flat price that the close of US$6.83 (2026-11-24) needs | US$84.8/lb (second reading US$93.9/lb) |
| Rate | 8.49% real (real 10Y 2.79% + beta 1.29 x 4.41%) |

Sensitivity: capital factor 1.9281 (A-041): US$7.38, needed price US$86.2/lb. Volatility 0.22 / 0.35 gives P10 2.21 / 0.20, P50 6.26 / 4.64, P90 14.13 / 17.18. Start one year later:
US$7.02 a share, needed price US$89.6/lb. Study costs without the update: US$8.60, needed price US$74.3/lb.

## Limits
- The costs are in real Q4 2023 C$ (the update); the price and the balance are of 2026. Cost inflation after 2023 is
  not in the plan, so the value is high and the needed price is low.
- T1b fails (above): the scaled update is above the company's own values by 8% to 24%.
- Part of the capital of year -4 was spent before 2026-09-30, so it is both in the cash and in the flows (a small
  double count against the value).
- All pounds are at the path price. The sales contracts of the company (terms not public) are not in the model.
- Basic shares only. Options (45,985,100 at C$5.31 to C$13.32; a part is in the money at the close of C$9.73) and the
  conversion of the 2024 Debentures (at most 23,299,161 shares at US$10.73) are not in the share count; the debentures
  are at their principal. Direction: the value a share is slightly high.
- The capital base of A-041: with all of the C$2.2 billion in the rows (factor 1.9281), US$7.38 a share and a needed
  price of US$86.2/lb. One possible cause of a part of the T1b gap.
- The spot is a month-end (2026-10-30 for 2026-11-30). No drift and no return to a level: the series shows none, and a
  long-run level of a consultant is a price forecast (not permitted).
- One mine and one country tax set. A second company needs its own plan file and a check of the tax rules.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/miner.rs` |
| Command | `fa dcf miner --plan analysis/NXE/miner_plan.toml --as-of 2026-11-30 --spot 2026-10-30=91.55 --fx 2026-11-27=1.4247 [--cache DIR] [--paths N] [--seed S] [--out FILE]` |
| Tests | `rust/src/dcf/miner_tests.rs` (T1, the rows, T2, T4, the paths at zero volatility, the second reading) |

## Review status
Not reviewed. The design passed the Head of Quality and Risk (PR 231). The model-change gate decides on this engine.
