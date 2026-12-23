# Model: look-through value of an ETF

Updated: 2026-12-23. Commit: 5b3dc599, and the changes after its review (not committed when this was written).

## Purpose
What is an ETF worth if each holding is worth its model value, and how much of the fund has a model? It is a screen,
not a reviewed valuation.

## Inputs
| Input | Source (variable, file or command) | Note |
|---|---|---|
| Holdings and net assets | `<cache>/TICKER/nport/*.xml` and `*.meta.json` (`fa fund holdings TICKER`) | Only a report filed on or before `--as-of` |
| Ticker of a line | `rust/src/market/fund_ticker_map.csv` (ISIN), else the name in `<cache>/_sec/company_tickers.json` | Accepted only if the close of the report date is within 8% of valUSD / balance |
| Model of a holding | the automatic model (`fa dcf screen`), facts filed on or before `--as-of` | `docs/models/auto-path-model.md`, `utility-excess-return.md` |
| Closes | `<cache>/T/prices.json` | The last close in the 10 days to the date; split table of the cache |
| Net asset value per share | `--nav`, `--nav-date` (from the issuer, typed by the user) | N-PORT has no share count |

## Method (short)
1. Take the newest report that was public on the date. Refuse a fund that is not a plain equity fund (A-054).
2. Give each equity line a ticker and check it with the price of the report date.
3. Move the weights to the date when each equity line has both closes; else keep the weights of the report date and
   say it with the weight of the lines that stop the move. A real fund nearly always has the old weights (a partial
   move mixes two dates).
4. Run the automatic model for the tickers. a = max(P50, 0) / close.
5. R = 1 + sum of w (a - 1) over the modelled lines. All other parts of the net assets count at the market value.
6. Range: full dependence (sum of P10, sum of P90); independence (sum of the means, minus or plus the root of the
   sum of the squares of w (P90 - P10) / 2). The lines of one company are one holding.
7. Covered share below 75%: "not a fund value", no headline number.

## Outputs
A low ratio is the known level of the automatic model against the market (`auto-path-model.md`). It is not evidence
that the fund is expensive; the output says so after the ratio.

The report and its age; the covered share; the weight with no model by reason and template; the largest lines; the
ratio of the covered part; R, the value in dollars and the two ranges; the premium or "not known" with the reason.
`--out FILE`: one CSV row for each line. Exit code: 0 a fund value, 3 no fund value or refused, 2 an error.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-054 | Limits and dependence | covered 75%; written options 0.1%; derivative 5%; other 10%; leverage 105%; equity 50% | Judgements, not registered in git before the first run |

The assumptions of the automatic model apply to each holding (`fa dcf assumptions`).

## Limits
- Each fault of `fa dcf auto` is in the value: no model for banks, insurers, REITs and companies with no positive
  model equity; debt of finance arms; outside owners. A reviewed model (`driver_model.toml`) is not used.
- The part with no model counts at the market value. R is not the value of that part.
- A date before today is not point in time for the tickers: the SEC ticker file and the ISIN map are those of today.
  A holding that left the exchange after that date gets no ticker and counts at 1. The output and the CSV say "not point
  in time" with the file date of `company_tickers.json`. That is the date of the copy on the machine (a clone sets it);
  the content can be older (in the store, last changed 2026-11-30).
- Written options are refused above 0.1% of net assets by market value. A fund with written options that are worth less
  on the report date (deep out of the money, near expiry) passes. Bought options count at their market value, not at
  their notional, in the 5% limit. The names of the option fields are those of the SEC form; no real option report was
  tested.
- Securities lending: the collateral is a cash line and the fund owes it back. The value ratio does not change. The
  lines with no model then add to more than 1 - covered share.
- A negative value counts as 0 on P10, P50, P90 (exact: a quantile of the floored value is the floored quantile) and on
  the mean (not exact: the mean of the floored paths is higher). So the sum of the means and the independence limit are
  a little low for a fund that holds such companies. The screen gives no paths to floor.
- The report is 60 days or more old when it becomes public, and the fund trades after it.
- A line finds no ticker after a new company name (GE Aerospace), for a foreign share with no US line, or for a
  ticker that is not in the SEC file of today. The name file is that of today (not point in time).
- Two share classes with one name can get one ticker (both Alphabet lines get GOOGL). The price check keeps them
  within 8%.
- A price file that ends more than 10 days before the date gives no close and no model.
- The independence limit takes the standard deviation from P10 to P90 as for a normal value. Long tails make the true
  range wider.
- A fund of loans or private assets has no value here. The ticket names the net asset value and discount history for
  it; this is not built.
- SPY is not in the SEC file of fund tickers, so `fa fund holdings SPY` cannot get it.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/fund_value.rs` |
| Model or parameter file | none |
| Command | `fa dcf fund TICKER [--as-of D] [--cache DIR] [--nav X --nav-date D2] [--out FILE]` |
| Tests | `rust/src/dcf/fund_value_tests.rs` (`cargo test --manifest-path rust/Cargo.toml --lib fund_value`) |

## Review status
Not reviewed.
