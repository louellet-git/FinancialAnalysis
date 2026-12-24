# Model: the base sleeve table (`fa trade base-sleeve`)

Updated: 2026-12-24, after the first run (`base-sleeve-limits-v1`).

Backtest: the table is a measurement of a fixed rule. It has no test and no trial (design, section 4). No option price.

## Purpose
The command makes the table of section 4 of `trading/research/2026-12-23-base-sleeve-design.md`. It finds the largest
share w of the market whose largest fall is not larger than the limit L of the owner.

## Inputs
| Input | Source | Note |
|---|---|---|
| L | `trading/sleeves/base-sleeve.toml`: `max_fall` (percent), `date`, `by_whom`, `words` | Committed and unchanged. Else the command reads no data |
| Series 1 | `macro/french` 5-factor file | Mkt-RF + RF and RF, 1963-07 to 2026-09 |
| Series 2 | `macro/french/F-F_Research_Data_Factors_daily_CSV_<date>.zip` | Mkt-RF + RF and RF, daily, 1993-02-01 to 2026-09-30; dividends are in it |
| Series 3 (stress) | `macro/shiller/shiller_monthly.csv`, `macro/fred/TB3MS.csv` | 1926 to 1962 |

**Rule for the file of L (Quality and Risk, 2026-12-23).** Only Quality and Risk merges a change to `trading/sleeves/base-sleeve.toml`. Its pull request shows where the owner typed the value. A file that an agent writes from a relayed word is refused.

**Before L: a registered list of limits (Quality and Risk, 2026-12-24).** `--limits trading/runs/<id>/registration.toml` prints one row for each limit of the list, and it does not read or write the file of L.
The registration is committed before the run. It has the list, the columns, the commit of the program and the sha256 of each data file; the command refuses the run if one of them does not agree.
The run writes its record in `trading/runs/<id>/`. The page shows each row and marks none. If the owner types a limit that is not in the list, a new registration with that limit runs first.

## Method (short)
1. Start with a capital of 1. Buy the share w. The cost is 0.10% of the traded value.
2. Check the share on the first trading day of each month, at the close of that day. A monthly series checks at each month start.
3. If the share is more than 5 points away from w, trade back to w and pay the cost.
4. For each w from 100% to 40%, measure each series.
5. Choose the largest w whose largest fall is not larger than L on series 1 and on series 2.

Series 2 is refused if it starts after 1993-02-01, ends before 2026-09-30, or has a month with fewer than 15 days.
Stress line: the return is (mean price + dividend / 12) / previous mean price - 1. The bill return is TB3MS / 12 from
1934-01 and 0% before (the store has no bill rate for 1926 to 1933).
The 0% bills of 1926 to 1933 cannot change w, because the stress line does not choose. TB3MS is a discount rate, a little below the yield.

## Outputs
Text only. For each series and w: return a year, volatility, largest fall with the peak, trough and recovery dates,
longest time below a peak in months, worst 12 months (series 2: 252 days), trades (the start is one), and the return
at 100% minus the return at w. Then the chosen w, or the statement that no w meets L, with the fall of
the stress line at 40% and exit code 1.

## Assumptions
The band, the cost, the check day and the list of w are frozen by the design (condition A). They have no record in
`docs/assumptions/`. The other choices are in "Method".

## Limits
- The past gives no upper limit of a fall. The stress line uses monthly means, so its falls are too small.
- Month ends hide a part of a fall in series 1.
- No fund fee, no tax, no interest on cash of the paper account.
- The mix claims no edge.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/trading/base_sleeve.rs`, `base_sleeve_limits.rs` |
| Commands | `fa trade base-sleeve --cache data/raw`; `fa trade base-sleeve --limits trading/runs/base-sleeve-limits-v1/registration.toml --cache data/raw` |
| Tests | `rust/src/trading/base_sleeve_tests.rs`, `base_sleeve_limits_tests.rs` |

## Review status
The registered run `base-sleeve-limits-v1` of 2026-12-24 agrees with a second calculation (`trading/research/2026-12-24-base-sleeve-limits.md`). Gate: the pull request of that page.
