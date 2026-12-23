# REIT Value Model: Design

Ticket `T-20261119-evaluator-reit`. No model code, value or score exists.
Data: store `/home/user/fa-data`, commit 385e6c48e, lists `rust/mapcheck/universe/*.txt` (2,113 tickers).

The facts give an approximate funds from operations (FFO), not adjusted FFO (AFFO).

## 1. Data

- Template `reit`: 97 tickers. HHH, JOE, CXW and FRMI leave (section 2). The set has 93.
- Mortgage REITs, found by name: 7 (NLY, AGNC, DX, ARR, STWD, RITM, BXMT). None is in the set.
- Not in the set: WY and RYN (timber, template `standard`), SKT (mapping FAIL, no year).

Percent of the set's company-years:

| Item (us-gaap tags) | 2010 | 2015 | 2020 | 2025 | all |
|---|---|---|---|---|---|
| Count | 56 | 80 | 90 | 93 | 1,305 |
| `NetIncomeLossAvailableToCommonStockholdersBasic`/`Diluted` | 82 | 79 | 79 | 84 | 81 |
| These or `NetIncomeLoss` | 100 | 100 | 100 | 100 | 100 |
| Depreciation: `DepreciationDepletionAndAmortization`, `DepreciationAndAmortization`, `DepreciationAmortizationAndAccretionNet`, `Depreciation` | 98 | 100 | 97 | 98 | 98 |
| Schedule III: `(SECScheduleIII)RealEstateAccumulatedDepreciationDepreciationExpense` | 84 | 90 | 84 | 84 | 86 |
| A gain tag (section 4) | 84 | 89 | 90 | 84 | 86 |
| Sale proceeds and no gain tag | 2 | 5 | 4 | 10 | 5 |
| `ImpairmentOfRealEstate`, `AssetImpairmentCharges`, `ImpairmentOfLongLivedAssets*` | 57 | 68 | 74 | 77 | 72 |
| Common dividend total | 89 | 92 | 96 | 96 | 94 |
| Diluted shares | 91 | 89 | 100 | 99 | 94 |
| `total_debt` (registry) | 30 | 82 | 78 | 73 | 74 |
| Operating cash flow | 100 | 99 | 100 | 100 | 99 |
| Acquisitions: `PaymentsToAcquireRealEstate` and similar | 84 | 84 | 80 | 80 | 82 |
| Development: `PaymentsToDevelopRealEstateAssets` and similar | 55 | 50 | 43 | 39 | 48 |
| `PaymentsForCapitalImprovements` | 45 | 51 | 38 | 34 | 44 |
| Same-store or maintenance capex | 0 | 0 | 0 | 0 | 0 |
| `DirectCostsOfLeasedAndRentedPropertyOrEquipment` | 54 | 46 | 26 | 23 | 36 |

- `CommonStockDividendsPerShareDeclared`/`CashPaid` or a total: 98%. PSA and SPG have no total in 2025.
- Schedule III depreciation / total depreciation: median 0.85, P10 0.54.
- The facts have no company tags. No reported FFO can check our FFO.

**AFFO.** Maintenance capex is not in the facts. `PaymentsForCapitalImprovements` mixes maintenance and growth. Thus we value the dividend, the cash that the holder gets. We invent no capex share.

## 2. The set

From facts filed by the date of the model:
1. the template of the last fiscal year is `reit`, and the mapping is not FAIL (FRMI is);
2. the company pays little income tax: the tax of 3 years is not above 10% of (net income + depreciation + tax) of 3 years.

SIC 6798 cannot be the rule: 990 tickers have no SIC code in the store. Towers and hotels stay.

## 3. The model

One quantity moves: FFO per diluted share, `f`.

- `f(t) = f(t-1) (1 + g(t))`, `t` = 1 to 10. `f(0)` is the last fiscal year.
- `g(t) = mu + c(t) + e(t)`
- Dividend per share: `d(t) = p f(t)`
- `V = sum d(t)/(1+k)^t + p f(10) (1+gT) / (k-gT) / (1+k)^10`

- `mu`: the median of all yearly growth values of `f` of the set, from fiscal years up to the date or cut. No own mean. No fade.
- `p`: the own median of dividend / `f` in 3 years, cut to the class P10 and P90, and not above 1.
- `gT = min(mu, L)`; `L` is the long-run growth of record A-001 (`terminal_mean_growth`).
- `k` = 10-year zero yield + beta x 4.41%, the rule of the automatic model. No floor.
- No value: `f(0)` not above 0; fewer than 3 years of `f` and dividend; `k - gT` below 1 point.

**Share issues.** All history is per share, so issues show in `g`.

**Common yearly shock.** For each past year `y`, `m(y)` is the median growth of the set. `c = m(y) - mu`. `e` is a residual `g - m(y)`.
- A path takes the `c` of consecutive years from a random start, circular. A crash and its recovery stay together.
- It draws `e` for each year from all residuals.
- Estimates limit growth to -50% and +50%.

**Earlier failures.**
- Different quantities: the test uses `f` and `p f`, the terms of `V`.
- No common shock: `c`.
- Level too low: no fade or second level in years 1 to 10.
- No better than the last value: not solved. The median is the last value plus a drift. T4 decides.

## 4. Inputs

- `FFO = I + s x (D - G + M)`.
  - `I`: income to common; else `NetIncomeLoss` - preferred dividends.
  - `s` = common equity / (common equity + noncontrolling interest).
  - `D`: the first total depreciation tag; else Schedule III; else `Depreciation`.
  - `M`: `ImpairmentOfRealEstate`; else `AssetImpairmentCharges`; else the long-lived asset tags. Absent = 0.
  - `G`: continuing gain (first of `GainLossOnSaleOfProperties`, `GainsLossesOnSalesOfInvestmentRealEstate`, `GainLossOnSaleOfPropertiesNetOfApplicableIncomeTaxes`, `GainLossOnDispositionOfAssets1`, `GainLossOnDispositionOfAssets`, `GainLossOnSaleOfPropertyPlantEquipment`, `DisposalGroupNotDiscontinuedOperationGainLossOnDisposal`) plus discontinued gain (first of `DiscontinuedOperationGainLossOnDisposalOfDiscontinuedOperationNetOfTax`, `GainLossOnDispositionOfRealEstateDiscontinuedOperations`).
- A year with property sale proceeds (`ProceedsFromSaleOf...`) above 1% of assets and no gain tag has no FFO.
- Dividend per share: the declared tag; else the paid tag; else the common total / diluted shares.
- Splits: `share_basis`. New variables go in `standard_variables.toml`.

Unlike the NAREIT form, this FFO omits joint ventures, and `D` can include other depreciation.

**Net asset value check (a table, not one number).**
- `E` = net income with noncontrolling interest + interest + tax + D - G + M.
- `NAV(c) = (E/c - debt - preferred - noncontrolling + cash) / shares`, for `c` = 5%, 6%, 7% and 8%.
- The model does not choose a `c`. No price gives an input.
- The page prints the price-implied `c` as a measurement.
- Debt: `total_debt`; else `SecuredDebt` + `UnsecuredDebt`; else no table.

## 5. Tests (pass rules fixed before any run)

| Test | Pass rule |
|---|---|
| T1 Fixed answers | Shocks off: a hand calculation of `V` within 1e-9. `p = 1`, `mu = gT = 0`: `V = f(0)/k`. A made-up filing gives the hand FFO |
| T2 Set | The two rules give the 93 tickers of section 1 |
| T3 Point in time | Cuts 2017 and 2020, `h` = 1, 2, 3. Quantities (a) `f(T+h)/f(T)`, (b) real dividend per share `(T+h)` / `f(T)`. Each of 12 cells: 75% to 85% inside P10 to P90, each tail 5% to 15% |
| T4 Use | Median absolute error of the model median of (a), mean of the 3 horizons, is below both rules at both cuts: (i) `f` stays; (ii) `f` grows at its own mean growth of the last 5 years |
| T5 No price | Three times the closes of a REIT give the same `V` |
| T6 Poison and cut | An absurd fact filed after the date changes no output |
| T7 Report, no pass rule | Terminal share; `V` at `k` - 1 and `k` + 1; refusals; T3 by year |

- Base years `T` start at the cut, with 5 FFO years up to `T` and 3 after. About 404 company-years (78 tickers) at cut 2017 and 220 (77) at cut 2020. The gain rule will lower these counts.
- Estimates use fiscal years up to the cut only. Real values have no limits. Real years with no FFO are counted.
- We keep 75% to 85%. Company-years of one year move together, so a pass is weak evidence.

**After the run.** No number changes for a pass. T1, T2, T5 and T6 must pass before a merge. If T3 or T4 fails, the model is a labelled screen, not for a decision, off by default (`--rules reit_model=1` sets it on). No list premium or sleeve uses it. A version 2 needs a new design and new data.

**Records.** A-051 (model, FFO, NAV, no AFFO), A-052 (set), `docs/models/reit-ffo.md`.

**Changes from the ticket, to decide.** No AFFO. No path of rental growth, margin, capital cost or rates. NAV is a table.

## 6. Limits and what is not blind

- The lists are the names of today (survivor bias).
- Restatements apply. The cut uses fiscal-year labels.
- Seen: tag coverage, the set, tax and dividend / cash flow medians, noncontrolling shares (median 0.5%, P90 8%), the depreciation ratio, test counts. The 10% limit and the gain rule came after this view.
- Not calculated: FFO, growth, `mu`, `p`, a shock, a value or a score.
- The author knows the history of 2009, 2020 and 2022.

## 7. Decisions of the head (2026-12-23, before any code and any score)

Where this section and a section above differ, this section is correct.

1. **Accepted:** no adjusted FFO, no path of rental growth or cost of new capital, and a net asset value table with no chosen rate. The acceptance of the ticket changes to "a dividend from FFO a share".
2. **Fewer pass cells.** Twelve coverage cells on the same company-years can fail a correct model by chance. The pass cells are these four:

| Cell | Data | Quantity |
|---|---|---|
| P1, P2 | Cuts 2016 to 2024, T+1, pooled | (a) `f(T+1)/f(T)`; (b) real dividend per share `(T+1)` / `f(T)` |
| P3, P4 | Cuts 2016 to 2022, T+3, pooled | the same at T+3 |

   For each cut `T`, the base year is `T` only, and the estimates use fiscal years up to `T`. T4 must hold in P1 and in P3 (pooled). The cuts 2017 and 2020, each year, and the groups hotels, offices, and all others are information.
   The first cut is 2016 because the common shock needs some past years (growth from 2010 or 2011).
3. **The strength of the test comes first.** Before a score is read, the program simulates the four cells 1,000 times with the model as the truth. All companies of one year get the same common shock. The page gives three numbers:
   the chance that a correct model passes the four coverage cells together, and the same chance for a band 1.5 times too wide and for a band 1.5 times too narrow. The head commits these numbers before the score.
4. **The rule for the limits.** If a correct model passes in fewer than 50% of the simulations, the limits (75% to 85%, tails 5% to 15%) become the central 90% range of the simulation for each cell. They are then fixed and committed.
   If a wrong band (1.5 times too wide or too narrow) then passes in more than 50%, the test cannot separate a good model from a bad one. The model is then a labelled screen with any score, and the page says so.
5. **An abnormal base year.** The value starts from the last year. The page prints a warning when `f(0)` is more than 50% from the median of the last 3 years. This is a warning only. It changes no value.
6. **Mortgage REITs.** They are not in the set. STWD and RITM have the template `standard`, and the automatic model gives them a cash-flow value today. That is a fault of the class rule: ticket `T-20261223-mortgage-reit-class`.
