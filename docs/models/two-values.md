# Model: two values for a stock (internal value and mark-to-market value)

Updated: 2026-11-30. Commit: see the pull request of `T-20261130-two-values-command`.

Backtest: not yet. The test of the design (Table 3 of `analysis/priors/mark_to_market_design_2026-11-30.md`) waits
for the weekly series of the market premium (Technology). Until it runs, the position in the band is a measurement
with no tested link to later returns.

## Purpose
`fa dcf price TICKER` answers a price request of the person: the value of one stock from the newest filing, rate and
price, two times, and the place of the price between the two values, on one page.

## Inputs
| Input | Source | Note |
|---|---|---|
| Company facts | The standard variables from `mapcheck`, public on the price date | As `fa dcf auto` |
| Parameter table | `analysis/priors/process_priors_2026-11-19.toml` | As `fa dcf auto` |
| Curve, beta, close | The cache, on the price date (`--price-date`, default today) | The curve rule of `fa dcf premium-series`: GSW at most 3 days old, else the par fit of the date. Run `fa sync` first |
| The list of the market premium | `rust/mapcheck/universe/sp500.txt` (`--tickers-file`) | Without the stock itself |

## Method (short)
1. Build the model of each stock of the list and of the stock (the automatic path model).
2. The internal value: the value at the means of the stock at our equity risk premium (4.41%).
3. The market premium: the premium for which the median value at the means / price of the list WITHOUT the stock is
   1.0 (the search of `fa dcf implied`), on the price date, in the same run. A company that is refused at our premium
   (also "no fixed point of the equity weight", A-039) is not in the median; the sector median of step 6 uses the same
   members. Change of 2026-11-30 (PR 373): before it, a company with no fixed point counted as 0, so the market
   premium of record moved. IBM on 2026-11-20 (store 48f0b33): 3.45% (416 stocks) and US$215.59, against 3.19% (429)
   and US$226.53 before; the sector BusEq 96 -> 89 stocks.
4. The mark-to-market value: the value at the means of the stock at that premium.
5. The position: (price - the lower value) / (the higher value - the lower value). The order of the two values depends
   on the market premium against 4.41%; the page names the lower and the higher one. When the two values differ by
   less than 2% of the price, the page says "band too narrow" and gives no position.
6. Context: mark-to-market value / price (1.00 = the median stock of the list; "S&P 500" only for the default list), the median of the same ratio in the
   sector (SIC code of the cache, Fama-French 12), and the P10, P50 and P90 of the path model at our premium.

## Rule of section 6 of the standards
The mark-to-market value is a measurement: its premium comes from the prices of the list. It never becomes an input
of the internal value, of the T1 test, or of a model choice.

The weekly series (`fa dcf premium-series --values-out FILE --less-out FILE`) uses the same functions: for each
Friday, the two values of each ticker, and s1 of the list without the name with the highest and the lowest value /
price at s1. The premium of a stock without itself is near one of the two (IBM, 2026-11-20: 3.11%, the first one; a number of the engine before PR 373, not run again).

## Outputs
The page (Markdown, `--out`): the answer, Table 1 (the two values and the price), Table 2 (the stock against the list
and the range of our model), the limits, one status line (the facts, the balance sheet, the engine and store commits).

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-001, A-002 | The automatic model | As `auto-path-model.md` | The same company model for both values |
| none | Measure | Value at the means | The market premium is defined on it (design, decision 1) |
| none | Group of the premium | S&P 500 without the stock | Design, decision 2 |
| none | Narrow band | 2% of the price | A display rule: no position below it |

## Limits
- The value at the means is not the expected value. The P50 of the path model is lower (IBM, 2026-11-20: 132.26
  against 174.63).
- The equity weight is the fixed point of the model's own equity value (A-039), so the close of the stock does not
  enter its two values. With the old rule (`--rules ew_fixed_point=0`, the close x the shares) BOTH values moved with
  the close: IBM on 2026-11-20, 232.94 / 174.98 / 151.13 at one third, one and three times the close (study
  `analysis/priors/equity_weight_study_2026-11-30.md`). The market premium does not move with the close in either rule.
- The list needs at least 30 other stocks with a value and a price (`MIN_LIST`); a smaller list gives no premium.
- The automatic model is a screen, not a reviewed valuation. A fault of the data (for example the current debt of a
  10-Q counted two times, `T-20261127-current-debt-two-times`) goes into both values.
- The sector is the SIC code of the filer today: not point in time.
- The P10 to P90 of the page is the range of the paths of the engine, not a value (IBM, 2026-11-20: a P10 near 1 USD).

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/auto_price.rs` (uses `rust/src/dcf/auto_implied.rs`) |
| Command | `fa dcf price TICKER [--price-date D] [--out FILE]` |
| Tests | `rust/src/dcf/auto_price_tests.rs` (the price of the stock does not move its premium; the position with both orders; the page); `rust/src/dcf/auto_premium_tests.rs` (the new outputs do not change s1; the poison test covers them) |

## Review status
Not reviewed. The design passed the read of the Head of Quality and Risk (2026-11-30).

## The rule for a price page (Quality and Risk, standing rule of 2026-12-02)
1. A page made by `fa dcf price` needs only a reproduction check when the engine commit has no change, since the last
   commit that Quality and Risk passed for the price command (now fd3d3b5), in `rust/src/dcf/` (the `auto*.rs` files,
   `cli.rs` and the engine files), the parameter table, `docs/assumptions/` or `financial_analysis/standard_variables.toml`.
   The page states the engine commit, the store commit, the command and that last passed commit. If `git diff
   <passed>..<engine>` on those paths is not empty, the page is not under this rule and goes to Quality and Risk.
2. The first line of the page: "Made by the gated command fa dcf price; reproduced, not reviewed."
3. A session or agent other than the author (another head, or the weekly sample of Quality and Risk) makes the
   reproduction with the same command, store and engine commit. The two pages are equal, except the status line and the
   line that reads the date of the run.
4. The page is a measurement for the owner. It is not a reviewed valuation and not a trade signal. A report used for a
   decision still needs the four-step review.

Open points of the page code (for a later change, not a block): the sentence "At this close the engine gives no reason
to buy" is advice wording; the code should write "the price is above both values of the model" (and keep "a
measurement, not a recommendation"). The line about an old close reads the date of the run, so a reproduction on a
later day can differ in that line. The page does not yet print the last passed commit; until it does, the author adds
it by hand.
