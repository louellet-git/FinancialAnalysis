# Insurer value model: design

Ticket `T-20261119-evaluator-insurer`. No model code, value or score exists.
The price measures and ranks; no input comes from a price level. Data: store `385e6c48e` (2026-12-22).

## 1. Data facts

- The three universe lists give 64 tickers with the template `insurer` (latest fiscal year). `BLK` and `AMP` are false members.
- Health plans (UNH, ELV, CI, CNC, HUM, MOH, OSCR) and brokers have the template `standard`. They are different businesses. Titles (FNF `standard`, FAF `bank`) stay out.
- Of the other 63, equity and net income exist for 38 in 2010 and 59 in 2025.
- A combined ratio is not reliable. Filers use different expense tags. Some probably include non-insurance or life business. SAFT and UVE parts exceed their total expenses.

**Decision: version 1 has no underwriting or investment drivers.** This differs from the ticket. A split adds processes that can fail, and no evidence shows that it adds value. The head accepts this (section 10).

## 2. Set

A company is in the set when, on the date of the model:

1. its template is `insurer`, and
2. its SIC code is 6300 to 6499, or the store has no SIC code for it.

This gives 62 tickers: 31 property and casualty, 17 life and health cover, 6 mortgage and bond cover, 4 reinsurers, 4 others (AIZ, ARX, L, HGTY). L holds CNA, so the class counts CNA two times. Class numbers come from `sp500`, `next500` and `next1000`. Version 1 has one class.

## 3. Base: equity without accumulated other comprehensive income (AOCI)

`B` = equity - preferred equity - AOCI.

- AOCI moves with interest rates. For life insurers, median AOCI / equity was +29% in 2020 and -73% in 2022.
- After the 2023 rule for long-duration contracts, AOCI also holds a liability remeasurement.
- Limit: `B` does not show a real loss from a rate rise. The report also gives the value with AOCI in `B(0)`.

AOCI rule: the parent tag `AccumulatedOtherComprehensiveIncomeLossNetOfTax`. If it is absent: AOCI of the year before + comprehensive income - net income. This agrees within 1% of equity in 585 of 661 test years. If neither exists, the year has no row. Never use zero.

## 4. Equations

- ROE: `r(t) = mu + phi (r(t-1) - mu) + e(t)`. ROE = net income to common / `B` at the start.
- Payout yield: `d(t) = max(0, d + u(t))`. `d(t)` = (common dividends + buybacks) / `B` at the start.
- Equity: `B(t) = B(t-1) (1 + r(t) - d(t))`.
- Value: `V = B(0) + sum_t (r(t) - k) B(t-1) / (1+k)^t + TV / (1+k)^10`; `TV = B(10) (mu - k) / (k - g)`.
- `g = min(A-001, mu - d)`. No value when `k - g` is below 1 point.
- A value a share is `V` / diluted shares.

Numbers:

- `mu` = `w` x own mean ROE + (1 - `w`) x class mean ROE. `w` uses the variance rule of the utility model.
- `d` = own median of 5 years, cut to the class P10 and P90.
- `phi` comes from `fit_ar1` on the class.
- `(e, u)` = one pair from one past company-year of the class, drawn with replacement. `e` is the centred ROE residual. `u` is `d(t)` minus the company mean.
- The estimates use ROE between -100% and +100%. The test counts each real value.

**Discount rate.** The rule of the automatic model: 10-year zero yield + beta x 4.41%. Beta is 2/3 raw + 1/3 of 1. No price history gives beta 1. No floor.

## 5. Known failures of earlier models

| Cause | Design |
|---|---|
| Different quantities | The test uses the model quantities: ROE, and `B*(t) = B*(t-1) + net income to common - common dividends - buybacks`, `B*(T) = B(T)`. Share issues and AOCI are not in `B*`. Reported equity is printed next to it. |
| Common yearly shock | AOCI leaves the base. Shocks come from real years, with their tails. A common factor does not change the band of one company. It does make one test year weak evidence. Thus test R1 uses 11 years. |
| ROE too low | `mu` shrinks to the class mean, not the median. No slope cap. Drawn residuals keep the skew. **This does not prove that the bias is gone.** |
| No better than the last value | No construction can prevent this. Test C5 decides. |

The past years hold only the shocks that occurred. At cut 2014, the data have no large rate rise.

## 6. Tests (pass rules fixed before any run)

**Date rule.** For cut `T`, an estimate uses only facts filed on or before 30 June of `T+1`. A company needs 5 fiscal years.

**Real values.** Year `t` and its opening `B` come from the first 10-K that reports year `t`. Both then use one accounting basis. A later restatement does not change them.

| Test | Pass rule |
|---|---|
| C1 Fixed answers | Shocks off: hand calculation within 1e-9. `r = k` gives `V = B(0)`. With fixed pairs and `mu = k`, `V` = present value of payouts and of `B(10)` within 1e-9. |
| C2 Set and AOCI | The rule gives the 62 tickers, without `BLK` and `AMP`. A fixture tests the three AOCI cases. |
| C3 No look-ahead | A poison fact filed after the date does not change the output. Truncated facts give the same output. |
| C4 No price | Three times the closes give the same value. |
| R1 Rolling coverage | Cuts 2014 to 2024, horizon T+1, pooled, for ROE and for `B*(T+1)/B(T)`. |
| R2, R3 Long coverage | Cut 2017 and cut 2020, T+1 to T+3 pooled, for both quantities. |
| C5 Use | The mean absolute error of the median ROE is below that of (a) the last ROE and (b) the class median. This must hold in R1, R2 and R3. |

Coverage pass, for each of the six cells: 75% to 85% inside P10 to P90, 5% to 15% below P10, and 5% to 15% above P90.

The bank design required each horizon alone. This design pools the horizons of R2 and R3, because one horizon at one cut is one year draw. This is less strict on horizons. R1 adds 11 years. The output prints each horizon and each year with no pass rule.

Counts with the parent AOCI tag: R1 about 430 company-years, R2 36 companies, R3 42. They move together by year.

Information only: `V / B(0)`, terminal share, `k` minus and plus 1 point, value with a full fade to `k`, value with AOCI, coverage by group, and share below P50.

## 7. After the run

- C1 to C4 must pass before a merge.
- R1, R2, R3 and C5 must all pass for any label other than "screen". Quality and Risk then decides the label.
- After one FAIL, the model is a labelled screen, not for a decision, off by default (`--rules insurer_model=1`). No page, list, premium or sleeve uses it.
- No number changes after the run. A version 2 needs new company-years.

## 8. Inputs and records

- One new variable: `accumulated_oci` (the parent tag). The head must approve it.
- In the registry now: `equity`, `preferred_equity`, `preferred_dividends`, `net_income_to_common`, `comprehensive_income`, `dividends_paid`, `repurchases_common_stock`, `shares_diluted`.
- Records: A-049 (form and numbers), A-050 (set and AOCI rule). Model document: `docs/models/insurer-value.md`.
- Code: extend `excess_return.rs` and `build_excess`. Do not copy them. Utility and bank outputs must not change.

## 9. What is not blind, and limits

- Seen: coverage counts; AOCI / equity by year; restatement counts; one equity identity check; median combined ratios of 31 companies.
- Not seen: any ROE level by year, persistence, forecast error or coverage.
- The author knows the bank and utility results and general insurance history. Design choices react to them.
- The lists hold today's names (survivor bias). Failed and bought insurers are absent.
- The SIC code is today's code.

## 10. Decisions of the head (2026-12-23, before any code and any score)

Where this section and a section above differ, this section is correct.

1. **No drivers in version 1: accepted.** The ticket asked for underwriting and investment drivers. The facts do not give one definition of the combined ratio. The acceptance of the ticket changes to "one ROE process".
2. **The variable `accumulated_oci`: accepted.** It is a memo variable. It changes no other variable, status or rollup.
3. **Fewer pass cells.** Six coverage cells and three use tests on the same company-years can fail a correct model by chance. The pass cells are these four:

| Cell | Data | Quantity |
|---|---|---|
| P1, P2 | Cuts 2014 to 2024, T+1, pooled | ROE; `B*(T+1)/B(T)` |
| P3, P4 | Cuts 2014 to 2022, T+3, pooled | ROE; `B*(T+3)/B(T)` |

   C5 must hold in P1 and in P3. R2, R3, each year and each group (property, life, mortgage, reinsurers) are printed as information.
4. **The strength of the test comes first.** Before a score is read, the program simulates the four cells 1,000 times with the model as the truth. The simulation gives the companies of one year a common part. The correlation of the ROE
   residuals inside a year, estimated on the years before the first cut, sets its size. The page gives three numbers:
   - the chance that a correct model passes the four coverage cells together;
   - the chance that a model with a band 1.5 times too wide passes;
   - the chance that a model with a band 1.5 times too narrow passes.
   Each true path uses the wrong or the correct band in the same way. The head commits these three numbers before the score.
5. **The rule for the limits.** If a correct model passes in fewer than 50% of the simulations, the limits (75% to 85%, tails 5% to 15%) become the central 90% range of the simulation for each cell. They are then fixed and committed.
   If a band 1.5 times too wide or too narrow then passes in more than 50%, the test cannot separate a good model from a bad one. The model is then a labelled screen with any score, and the page says so.
6. **Limit of the test years.** The years 2020 to 2023 have the pandemic claims and the rate rise. They are in the test, and in no estimate of an earlier cut.

## 11. Corrections after the read of Quality and Risk (2026-12-23, before a score)

This section wins over all sections above. Points 4 and 5 of section 10 are out.

**The strength of the test (replaces the earlier points on the simulation and on the limits).**
1. **Pass rule of a cell.** Inside P10 to P90: 75% to 85%. Each tail: 5% to 15%. New: the share below P50 is 40% to 60%. The last rule finds a shifted band, which was the fault of the bank model.
2. **The limits can get wider one time, up to a fixed cap.** If a correct model passes the four cells together in fewer than 50% of the simulations, each limit moves out to the central 90% range
   of the simulation where that range is wider, and it never gets narrower than the design limit. (Words corrected on 2026-12-23, before the score. The code had this rule at 02:15 UTC, before the first output at 03:09 UTC.) The cap:
   inside 70% to 90%; each tail 3% to 20%; below P50 35% to 65%.
3. **Four wrong models** go through the same simulation: a band 1.5 times too wide, a band 1.5 times too narrow, a median 0.3 standard deviations too high, and a median 0.3 standard deviations too low.
   Each one must pass in 20% or fewer of the simulations. If one passes more often, or if a correct model passes in fewer than 50% at the cap, the test cannot decide.
   The model is then a labelled screen with any score, and the page says so.
4. **Two separate commands.** One command makes the simulation, and one makes the score. A test changes all outcome values and shows that the numbers of the simulation do not move. The output of the simulation goes into the repo with its record
   (code commit, SHA-256 of the program, store commit, seed, command) before the score run. Quality and Risk reads it first. The code of the model does not change between the two. The page counts each run of the simulation.
5. **Weak evidence in each case.** P1 and P2 have one common draw for each year. P3 and P4 use windows of 3 years that overlap, so they hold about 3 independent periods. The lists hold today's names.
6. **The common part.** The size is the correlation inside a year of the standardized ROE residuals (residual / own standard deviation of the company), by the one-way random-effects estimator (analysis of variance), on the years filed before the
   first cut. It is cut to 0 to 0.5. About 4 years give it, so it is not exact. The output also gives the numbers of points 2 and 3 at 0.5 and at 2 times the estimate (not above 0.5). The estimate itself sets the limits.

**The base without AOCI (fault 4).**
- An information table gives, for each year and 2022 by itself, the change of equity with AOCI and the change of `B`. The page says that P2 and P4 cannot show the loss of a rate rise, and that this is the largest risk of an insurer.
- We take out all of AOCI, not only the securities part. Reason: the parts have tags, but their sum agrees with the total in only 69 of 166 years, and two rules would give two kinds of equity in one class.
  Where the tags of the parts exist, the page prints the other part (currency, pension) as a share of equity, for example for AFL.
- The page prints the change of basis of 2023 (long-duration contracts) for the cuts 2020 to 2022 of P4.

**The set (fault 5).** The template is that of the date of the cut, from facts filed by then. The SIC code is of today, and the page says so. The page prints the share of the base years with no outcome, by reason.

**Dividends (fault 6).** Common dividends = `dividends_paid` - `preferred_dividends`, because the first tag of `dividends_paid` includes the preferred dividends. The reason text of the excluded pattern for AOCI in `standard_variables.toml` changes with the new variable.

**Condition of Quality and Risk (2026-12-23, accepted).** Next to P2 and P4, the page prints the same two cells with equity that includes all of AOCI. This is information only. The pass rule stays on the base without AOCI.

## 12. Corrections after the build (2026-12-23, before a score). This section wins.

No score was run. The simulation ran on the cuts 2014 to 2024 (a correct model passes the four cells together in 50.9% of 1,000 simulations, with a
standard error of 1.6 points). The head saw this number before the change of point 1. That output is not used.

1. **The first cut is 2016, not 2014.** The base years 2012 to 2015 are blind years of the repo (`rust/src/dcf/blind.rs`), and a score command that
   holds one is refused. The design missed this rule. The guard stays. P1 and P2: cuts 2016 to 2024. P3 and P4: cuts 2016 to 2022.
   The reason is the rule and not the strength number. Fewer cuts can only make the test weaker.
2. **The least number of pairs stays at 150**, as in the utility and bank class. The build removed it, because cut 2014 has 145 pairs. If cut 2016 has fewer
   than 150, the build stops and the head decides before a simulation.
3. **A new simulation**, with the rules of section 11: design limits first, then one widening up to the cap, then "cannot decide". It is the record.
   The page counts all runs: 3 started and 2 complete before this section.
4. **Dividends.** Preferred dividends are subtracted only when the source tag of `dividends_paid` holds all classes (`PaymentsOfDividends`), as in the
   bank model. The formula of section 11 would subtract them two times for a tag with common dividends only.
5. **The parts of AOCI.** The program reads standard variables only, so it does not read the two raw tags of the parts. A one-time script outside the repo makes
   the table for the page, with its method.
6. **The simulation reads later values into memory** to decide if an outcome exists. It prints none, and a test shows that its numbers do not move when all
   later values change size.

**The widening (point 2 of section 11), how the program does it.** A limit moves out to the central 90% range of the simulation, not past the cap, and it never gets
narrower than the design limit. This was in the code before the first simulation number. The words "the limits become the central 90% range" could also make a limit narrower,
but the rule is "the limits can get wider one time". The result of the simulation of record: 43.1% at the design limits, 65.2% at the widened limits
(39.0% if the common part is 2 times the estimate). P1 and P2 keep the design limits; P3 and P4 get wider.
