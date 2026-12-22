# Design: start the automatic model from the last four quarters

Head of Fundamental Research, 2026-12-22. Ticket `T-20261222-base-revenue-four-quarters`. Written before any code and any run.
Changed on the same day after the read of Quality and Risk (also before any code): the third arm and the limit of Q4, the report line on
the limits, and the rule for premiums in section 5.

**What changes for a reader of a price page:** the value starts from what the company sold in the last four quarters, not in the last
fiscal year. The change is largest for a company that grows or falls fast, and late in its fiscal year.

## 1. The fault

`fa dcf auto` takes revenue, margin and pay in shares from the last fiscal year. Year 1 of the forecast is the fiscal year after it. The
balance sheet and the discount already use the last 10-Q (traps 194 and 261). So the model forecasts a year of which up to three
quarters are already reported, and it does not read them. Example: NVDA on 2026-11-21 has a base of 215.9 billion USD; the last four
quarters are 361.8 billion USD.

## 2. The rule

**Table 1: One change of the input data; the model code stays.**

| Part | Rule |
|---|---|
| Rolled year | For fiscal year k and the last 10-Q of year k+1: `rolled(k) = fiscal year(k) + year to date(k+1) - year to date(k)`. It ends on the date of the 10-Q. Its filing date is that of the 10-Q |
| History | Each year of the history is rolled in the same way, with the same quarter. So the years stay one year apart, no quarter counts two times, and the growth is a change over one full year |
| Then | The builder gets the rolled years in place of the fiscal years. Growth, margin, base, discount and balance sheet follow from the same code. Year 1 is the year after the 10-Q |
| Point in time | Only facts filed on or before the model date |
| Necessary flows | Revenue, operating cash flow and capex: each needs both year-to-date values, with lengths that differ by 10 days or less |
| Other flows | Purchases of businesses: no value in the 10-Q counts as 0 (as in the 10-K now). Pay in shares, interest, tax and the rest: with no value in the 10-Q, the share of revenue of the fiscal year stays, with a warning |
| Change of scope | A 10-Q can give the old year to date again with a different scope (a sold business). Then the roll mixes two scopes. The rule is in the list of choices in section 3 ("One scope in each year") |
| Return to the fiscal year | The model uses the fiscal years, as now, and prints the reason, when: no 10-Q is later than the 10-K; a necessary flow is not complete; the base year has two scopes; or the rolled history has fewer years than the model needs, or is more than 2 years shorter than the fiscal history |

No number of this rule comes from a fit or from a price. The limits (10 days, 1%, 2 years) are fixed here. The growth and margin table of the
panel stays: it is made from steps of one year, and the rolled years also have steps of one year.

## 3. The tests, with the pass rules

The data are not blind: this area read these companies before. There is one rule and one score run. No rule changes after a result.

**Table 2: The tests.**

| Test | Rule to pass |
|---|---|
| Q1 fixed answers | A company made by hand: rolled revenue, flows, dates and growth equal the hand values to 1e-9. One case for each reason of return to the fiscal year, and one for a quarter of 14 weeks |
| Q2 no other change | Rule off: the output is byte-equal to the engine of `main` for the tickers of Table 3. Rule on, with a model date before the first 10-Q of the year: also byte-equal |
| Q3 no look-ahead | A false fact filed after the model date changes nothing. The same fact filed on the date changes the value |
| Q4 smaller error (the score) | Base dates: each first, second and third quarter from 2017; the model date is the filing date of the 10-Q; process table from the fiscal years to 2015. Actual: revenue of the 4 quarters that end 1 year and 2 years after the base. New: the P50 of the rolled model. Old: the P50 of the fiscal-year model, read at the same end date between its two years (linear in the logarithm). Error: absolute value of ln(P50 / actual), the same company and date in both. **Pass: (new - old) is below 0 by the limit at 1 year, and not above 0 by the limit at 2 years** |
| Q4b the roll against a move of the level | Third arm, "level moved": the P50 of year h of the fiscal-year model x (rolled revenue / fiscal-year revenue), h = 1 and 2. It uses the same later facts in the simplest way. Pass: (new - level moved) is not above 0 by the limit at 1 year and at 2 years. If only this test fails, the rule can go on, and the record says "a move of the level does as well" |
| Q5 free cash flow | The same dates. Error: absolute difference / base revenue of the rolled year. Pass: (new - old) is not above 0 by the limit at 1 year and at 2 years |
| Q6 width of the bands | The share of the actuals inside P10 to P90, revenue and free cash flow, 1 to 3 years, on the rolled bases, against the fiscal-year bases of the same companies and years. Pass: no row is farther from 80% than the fiscal-year row by more than 2 points |

**The limit for Q4, Q4b and Q5:** one mean difference for each calendar year of the base; then a t test on these G means, with G - 1 degrees of
freedom, at the 97.5% point (2.447 for G = 7, 2.365 for 8, 2.306 for 9). G counts the calendar years from 2017 with 20 or more companies. The
command counts G and prints it before the scores.

**Choices of the score command, written before its first run:**
- Companies: all tickers of the store with the template `standard`, as in `fa dcf pit`. The table is estimated from the years to 2015.
- **The reserved years 2012 to 2015 are not scored** (`rust/src/dcf/blind.rs`; standing rule: no run on the blind cuts of M6). The first text said
  "from 2015", which was wrong. A base in 2016 has 2015 as its last fiscal year, so the first scored base is in 2017, with 2016 as its last fiscal
  year. The command calls the same guard as `fa dcf pit`.
- A base counts when its 10-Q was filed 100 days or less after the quarter end and the 10-K of the year before is public. The mapping reads only facts
  filed on or before the model date. A base that does not roll has two equal models: it is counted by reason and not scored.
- The actual value of the four quarters comes from the facts of today, with the same rule. When it cannot roll (a flow or the scope),
  there is no actual value.
- **One scope in each year** (condition of Quality and Risk, 2026-12-22). A filer gives a fiscal year three times, but a quarter only two times: in
  its 10-Q and in the 10-Q one year later. So an old fiscal year can have a newer scope than its year to date. For each year the code
  finds the fiscal-year revenue that has the scope of the year to date: the last 10-K before the last filing of the quarter; or the first
  10-K after it, when the filer gave the quarter again with a revenue that differs by more than the limit.
  - Base year: if that revenue differs from the fiscal-year revenue by more than 1%, or no 10-K has it, the base does not roll.
  - Older year: the year-to-date revenue is multiplied by (fiscal-year revenue that the model reads) / (fiscal-year revenue in the
    scope of the quarter). The assumption: the changed part has the same share of the quarter as of the year. If no 10-K has it, the history stops.
  - The other flows stay as filed: many filers do not give the cash flow again.
- **Seen before the score: counts only** (47 companies, bases from 2017; no error and no score was printed):
  | Scope rule | Bases that roll | Too short a history |
  |---|---:|---:|
  | limit on each old year, history stops (first code) | 538 | 281 |
  | no check of an old year (the text that Quality and Risk read) | 805 | 42 |
  | one scope, the history stops at a mixed year | 618 | 206 |
  | one scope, with the factor (this rule) | 808 | 42 |
- Quality and Risk accepted the factor (2026-12-22, before the score) with three conditions: the record A-047 names the assumption; the
  command prints the number of bases with a factor and the P10, P50 and P90 of the factors before the scores; and a report line with no pass
  rule gives Q4 and Q4b on the bases with every factor equal to 1. No limit on the factor is added after the score.
- Correction before the score: the real four quarters had no scope check after the change above. They have it again (785 bases in the same check).
- A year of the history needs the revenue only; the base year needs the three necessary flows.
- Free cash flow: the quantity of `fa dcf pit` for the rules of the model, with the tax rate of each model. Between two years, the P50 of the old model is
  linear for free cash flow.
- 2,000 paths, seed 7.

If Q1, Q2 or Q3 fails, the code is wrong and is corrected. If Q4, Q5 or Q6 fails, the rule stays off by default, the result goes on record, and
no price page changes. Q4 can pass almost by its form, because the new model reads later facts. So Q4 shows only that the
roll is done correctly, and Q4b shows if the rolled history adds something. It does not show an edge against the price.

## 4. Before and after

**Table 3: The set, fixed now. It is a report, not a test.**

| Set | Output |
|---|---|
| IBM, NVDA, MSFT, AAPL, JNJ, WMT, MU, DUOL, T, CAT | Base revenue, growth of year 1, P10, P50 and P90, old and new, on one store date |
| The S&P 500 list | The number of companies that roll and that do not, by reason; the change of the P50: median, 10th and 90th percentile; the companies that get or lose a value |
| The three limits | How many companies change between roll and return when each limit (10 days, 1%, 2 years) is halved and doubled |

A large change of a value is not a reason to change the rule.

## 5. What else moves

- **The implied premium.** A premium is a property of the model that implied it. So no number combines the two bases: a value from the new base
  never uses a premium implied by the old base. `fa dcf price` and `fa dcf attribute` make their premium in the same run, with the same
  rule, and the page names the rule. The stored weekly series (`fa dcf premium-series`) keeps the old base until the Head of Economics
  takes a new version. A page can show both side by side, each with the name of its rule on the same line.
- **If the rule becomes the default,** the numbers of record of `fa dcf auto` change. That is a model change (section 5 of the standards): its gate
  and its records are in the same pull request.
- **Not changed:** the paper sleeve (its engine is pinned), the frozen forecasts of T1 (PR 252), the reviewed driver models, the
  frozen reports, and the results of M2, V5 and M6.
- **Records:** a new assumption record for the base (the rule and its three limits), the model document of the automatic model, trap 194.
- **Code:** the year-to-date values come from the mapping program `rust/mapcheck` (no new variable); the roll is in `rust/src/dcf/`.

## 6. Limits

- The panel table comes from fiscal years. Q6 is the check that it fits the rolled years.
- Today's list has survivors only. The two models of Q4 share this fault.
- A company with strong seasons is safe, because each rolled year has four different quarters.
- A year of 53 weeks stays in (trap 172).
