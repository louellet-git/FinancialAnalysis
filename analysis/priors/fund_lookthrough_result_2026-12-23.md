# Result: the look-through value of an ETF (`fa dcf fund`)

Ticket `T-20261119-evaluator-etf-fund`. Design: `fund_lookthrough_design_2026-12-23.md`. No input or limit is set from
the price of a fund. A screen, not a reviewed valuation. Not audited.

## Question
Does one command give the look-through value of a real S&P 500 ETF, and does it agree with the S&P 500 models of
`fa dcf screen`?

This is a screen. The limits of record A-054 were not registered in git before the run (design page, "Order of the
work").

**Answer:** yes for IVV. Value / net asset value 0.651 with a covered share of 85.8%. Each holding has the same model
value as in the screen; the difference of the totals is from the weights and from the part with no model. URA has no
fund value.

## Data and commands
Store `fa-data` commit 385e6c48e (read only). IVV N-PORT: `fa fund holdings IVV --cache CACHE` (5 SEC requests,
2 seconds between them, 2026-12-23). CACHE is a scratch folder of links to the store, with the IVV reports.
SPY is not in the SEC fund ticker file, so IVV is used. Seed 7, 4,000 paths. SHA-256 of `fa`:
`e649aeb9acdcc615b881e28e473609ff8927f41e307bc3de19d24567104010b1` (commit `2fddabc1` with the changes after the
review; all runs of the four commands below and of `fa dcf drivers IBM` again on 2026-12-23).

```bash
fa dcf fund IVV --as-of 2026-12-23 --cache CACHE --out ivv.csv
fa dcf fund URA --as-of 2026-12-23 --cache CACHE
fa dcf fund URA --as-of 2026-12-01 --cache CACHE
fa dcf screen --tickers-file rust/mapcheck/universe/sp500.txt --cache CACHE --as-of 2026-12-23 --out screen.csv
```

## IVV (as of 2026-12-23)
Report date 2026-09-30, filed 2026-11-27, 84 days old; net assets $881.269 bn. 503 equity lines, 416 with a model.
Weights of the report date, not of 2026-12-23: 7 lines with 0.8% of net assets have no close at both dates, and the
move needs all lines.

| Measure | Value |
|---|---|
| Covered share of net assets | 85.8% |
| Covered part alone, value / market value | 0.594 |
| Value / net asset value | 0.651 |
| Look-through value of the fund | $574.020 bn |
| P10 to P90, full dependence | 0.281 to 1.616 |
| P10 to P90, independence | 0.724 to 0.906 (centre 0.815, the sum of the means) |
| Premium of the price to the net asset value | not known (no share count in N-PORT) |

No model (1 - covered share = 14.2%; the lines below add to 14.4% because the net liabilities are 0.2%): no positive model equity at the fixed point 5.3% (10 lines, for example AMZN), bank 4.9% (23),
REIT 1.6% (27), insurer 1.4% (19), no ticker for the name 0.7% (4), cash 0.3%, other causes 0.2%. In templates with no
model: 8.0% (bank, insurer, REIT, new).

## IVV against the sum of the S&P 500 models
The screen gives 420 of 503 tickers a value. Sum of (P50 x shares) over sum of (price x shares), negative P50 as 0:

| Step | Value / market value | What changes |
|---|---|---|
| 1. Screen, sum of the models | 0.5904 ($34.50 tn / $58.44 tn) | full share counts, today's list; Alphabet, Fox and News Corp two times |
| 2. One line for each company | 0.6050 (417 companies) | the second share class is out |
| 3. IVV weights, same model values | 0.5936 (85.8% of net assets) | free-float weights of 2026-09-30 |
| 4. `fa dcf fund` covered part | 0.594 | no model value differs by more than 0.001 |
| 5. `fa dcf fund` value / net asset value | 0.651 | the 14.2% with no model counts at 1 |

Step 4 against step 1 to 3 uses the same screen code and the same model values. It checks the arithmetic and the
weights only; it is not an independent check of a value.

The step 5 is the large one. It is an assumption (ratio 1), not a result of a model. The low ratio of the covered part
is the known level of the automatic model against the market (`docs/models/auto-path-model.md`, limits); it is not
evidence that the fund is expensive.

## URA
| As of | Report date | Covered share | Result |
|---|---|---|---|
| 2026-12-23 | 2026-07-31 (145 days) | 0.0% | not a fund value: the price files of the US lines end 2026-11-24 |
| 2026-12-01 | 2026-07-31 (123 days) | 6.5% (LEU, SMR) | not a fund value; covered part alone 0.864 |

On 2026-12-01: no ticker for the name 33.2% (28 lines, foreign shares and the Sprott trust), reporting currency CAD
31.0% (Cameco, NexGen, Denison), no price file or close 11.7%, no positive model equity 7.8% (UEC, UUUU), a company
with no revenue 6.1% (Oklo), no us-gaap data 3.1%, cash 3.4%.

## Checks
- Poison test on URA: a report filed 2026-12-02 does not change the output of 2026-12-01 (the two outputs are equal).
  The same file with the filing date 2026-11-30 is read. Unit test: `a_report_that_is_not_public_on_the_date_is_not_read`.
- The poison test on URA and the run of 2026-09-28 below were made with the program before the review
  (SHA-256 `529b0a80…`); the report selection did not change.
- `--as-of 2026-09-28` reads the report of 2026-04-30, not that of 2026-07-31 (filed 2026-09-29).
- `fa dcf drivers IBM`: $83.84 / $151.84 / $258.03 (no change).

## Changes after the first run
The first run of IVV (covered 85.6%, ratio 0.652) showed two faults. (1) The independence band was around the sum of
the P50 (0.604 to 0.788) and did not have the sum of the means in it: the centre is now the sum of the means. (2) 12
lines found no ticker because of name forms of the SEC ("HORTON D R INC", "US BANCORP \DE\"): 4 stay. No limit changed.

## Changes after the review
Written options above 0.1% of net assets are refused; a past date prints "not point in time"; the output says what a
low ratio is and why the weights are old. No number of IVV or URA moved. 20 unit tests (`--lib fund_value`).

## Limits
- Survivorship and names: the ticker file and the S&P 500 list are those of today. Only D = today was run for IVV.
- A holding with a model can have a wrong model (`fa dcf auto`, limits). Reviewed models are not used.
- The stored filing dates of the facts can be later than the first filing (trap #4): safe, not exact.
- A holding with outside owners has a value that is too high (record A-053). `fa dcf fund` does not print that warning; use `fa dcf screen` for the names.
