# Utility Value Model: Design

*An excess-return model on book equity for the regulated utilities: the set, the equations, the inputs, the decisions
and the tests. Ticket `T-20261120-evaluator-utility` (chain row V3). Nothing is built before the read of Quality and
Risk.*

**Why.** The free-cash-flow model gives no value to a regulated utility. A utility invests more than its operating cash
flow for years, because its rate base grows and earns a regulated return. On 2026-11-20, 16 of the 28 companies with no
value (the equity-weight study, A-039) are utilities. The study `analysis/priors/bank_utility_study_2026-11-20.md`
(Part B) measured the data; this design uses its numbers and adds no new fitted number.

## 1. The set

The template `utility`: a company with any of the tags `PublicUtilitiesPropertyPlantAndEquipmentNet`, `...PlantInService`,
`PublicUtilitiesAllowanceForFundsUsedDuringConstruction...`, `UtilitiesOperatingExpenseMaintenanceAndOperations` in a
fiscal year that ends after 2024-06-30, or with (regulatory assets + regulatory liabilities) / total assets of 7% or
more (the rule of the study: 36 tickers, no false member). The independent producers (CEG, NRG, AES, VST, TLN) have no
rate base: they stay in the free-cash-flow model (decision of this head; reason: no regulated return, so the excess
return model has no anchor for them).

## 2. The model (version 1)

Excess return on book equity, 10 explicit years, the same path engine form as the other models (a value at the means
and paths):
- ROE: `r(t) = mu + phi (r(t-1) - mu) + e(t)`, `phi = 0.20`, `sd(e) = 5.8` points (study B4: 323 pairs). `mu` = 0.10 x
  the own mean of the last ROE years + 0.90 x the class median 10.1% (the weight of the own mean that the study measured:
  `tau` 0.7 points).
- Book equity: `B(t) = B(t-1) (1 + r(t) (1 - pi))`, with `pi` = the own median net payout ((dividends + buybacks - share
  issues) / net income) of the last 5 years, cut to the class P10 and P90 of the study (0.48 and 1.04).
  Correction of the head, 2026-11-30, after the first build: gross payout (dividends + buybacks), because the value is a value a share; U3 equity on book value per share.
- Value: `V = B(0) + sum_t (r(t) - k) B(t-1) / (1 + k)^t + TV / (1 + k)^10`, with
  `TV = B(10) (mu - k) / (k - g)` and `g = min(the long-run growth of A-001, mu (1 - pi))`. If `k - g` is below 1
  point, the model gives no value (a refusal).
- Cost of equity `k`: the rule of the automatic model (the 10-year yield of the curve + beta x 4.41%; beta 2/3 raw + 1/3
  of 1, weekly returns of 5 years). No floor (decision of this head; reason: one rule for all companies; a floor is a
  judgment with no measure). The page shows the value at `k` - 1 and `k` + 1 point.
- The price of the stock is never an input. The equity is the book value of the last 10-K or 10-Q filed before the date.
- The basis (change 3 of the read): `B` is common equity, without preferred stock and without noncontrolling interests;
  the ROE is net income to common (after preferred dividends) over the common equity at the start of the year; the
  value a share uses the diluted shares, as in the other models.
- The class numbers (change 1 of the read): the class median of the ROE, the P10 and P90 of the net payout, `phi`,
  `sigma` and the weight of the own mean are computed by the code from the company-years of the utility set that were
  filed before the date of the model (the as-of date, or the cut of `fa dcf pit`); the template membership also uses
  only the data filed before that date. The study numbers above are the values of these numbers on all years; the code
  does not copy them.

## 2a. Which of the 28 companies with no value get one

The 28 companies with no value on 2026-11-20 (A-039, `analysis/priors/equity_weight_study_2026-11-30.md`, Table 3):
- **A value from this model (15 regulated utilities of the 34):** AEE, ATO, AWK, CMS, CNP, D, EVRG, EXC, LNT, NEE, NI,
  PCG, PNW, SRE, XEL.
- **No value from this model (13):** CEG (an independent producer: no rate base; it stays in the free-cash-flow
  model, section 1). COIN and HOOD (finance: a later class of E3.S1, the bank and broker form). AMZN, APD, AXON, DDOG,
  INTC, LITE, OKTA, RDDT, TTWO, TWLO (a limit of the free-cash-flow model for large planned spending or losses; not a
  class of this model).
The chain row V3 says 16; the count is 15 because CEG is a producer. If the producers get a class later, CEG is the
16th.

## 2b. One form for the utilities and the banks

The engine form is general: "excess return on book equity" with the inputs `B(0)`, the ROE process (`mu`, `phi`,
`sigma`), the net payout `pi`, the cost of equity `k` and the terminal rule. The utility evaluator only fills these
from its class numbers. The bank model (`T-20261119-evaluator-bank`) fills the same form with its own class numbers
(the study, Part A); no part of the form is specific to a utility.

## 2c. Mixed holding companies (a note for the reader of U4 and U6)

The 7% rule can take a company with large parts that are not regulated. The regulated share is not clear for: UGI
(propane and utilities; regulatory share 1.9%), NEE (FPL and a large renewable producer), NFG (gas utility and gas
production), SRE (utilities and an LNG and infrastructure business), PEG (utility and nuclear generation) and DTE
(utilities and a non-utility business). Their value from this model treats the whole equity as regulated.

## 3. Inputs

All in the registry today (study, coverage 31 to 34 of 34): net income to common, common equity, dividends, buybacks,
share issues, shares. The only code change of `rust/mapcheck` is the template rule of section 1. The rate base tags and
the allowed return of each state (the step 2 of the ticket) are not in version 1.

## 3a. Tests (pass rules written before the first run)

| Test | Pass rule |
|---|---|
| U1 Fixed answers | With the shocks off, a hand calculation of `V` for one made-up company within 1e-9 |
| U2 Template | The rule finds the 34 regulated utilities of the study and none of the producers CEG and NRG as `utility` |
| U3 Point in time | `fa dcf pit` with the utility rows, cut 2017 and cut 2020: the ROE and the growth of equity at T+1 to T+3 inside P10 to P90 in 75% to 85% of the company-years, each tail 5% to 15% |
| U4 Coverage (not a validity test: `B(0)` plus the spreads is above 0 almost always) | `fa dcf screen --as-of 2026-11-20`: a value above 0 for each of the 34 utilities, the 15 with no value under A-039 included (section 2a) |
| U6 Report (no pass rule, no tuning) | For the 34: the distribution of `V / B(0)`, the share of `V` from the terminal value, and the value at `k` - 1 and `k` + 1 point. A flag for each company with a terminal share above 60% of `V`, or with `k - g` below 2 points (near the refusal line `(mu - k) / (k - g)` moves fast; with no beta floor a low-beta utility has `k` near 7% and `g` near 4%) |
| U5 No price | Three times the closes of a utility give the same value (the beta reads returns) |

Correction of the head, 2026-11-30, after the first build: gross payout (dividends + buybacks), because the value is a value a share; U3 equity on book value per share.

U3 is not blind (the study used all years), but its class numbers come only from the data before each cut (change 1). If U4 fails for a company, the page says why; no number is changed to make
it pass.

## 4. Decisions and size

Decisions of this head (system decisions, the delegation of 2026-11-30): the producers stay in the free-cash-flow
model; no beta floor; the terminal ROE is `mu` (the allowed return persists; regulation resets the ROE to it); the
allowed return of each state is not an input in version 1. The decisions go to the gate with this design.

Size: about 80 to 120 USD of the weekly limit (the engine form, the template, five tests, one gate). The bank model
(`T-20261119-evaluator-bank`) can use the same engine form later.

Status: the read of Quality and Risk of 2026-11-30: PASS with 4 changes (in this file). The code follows.

**Note of the build (2026-11-30).** U3 failed (the table is in `docs/models/utility-excess-return.md`, Limits). The U3
quantity changed in the build commit from the growth of equity to book value per share (the gross payout correction);
both rows fail and both are shown. The model gate passed the model as a labelled screen, not for a decision.
