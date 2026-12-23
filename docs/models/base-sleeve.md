# Model: the base sleeve table (`fa trade base-sleeve`)

Updated: 2026-12-23. Commit: branch `claude/quant-base-sleeve-table`, before the first run.

Backtest: the table is a measurement of a fixed rule. It has no test and no trial (design, section 4). No option price.

## Purpose
The command makes the table of section 4 of `trading/research/2026-12-23-base-sleeve-design.md`. It finds the largest
share w of the market whose largest fall is not larger than the limit L of the owner.

## Inputs
| Input | Source | Note |
|---|---|---|
| L | `--max-fall`, in percent | Necessary. Without it, the command reads no data |
| Series 1 | `macro/french` 5-factor file | Mkt-RF + RF and RF, 1963-07 to 2026-09 |
| Series 2 | `trading/SPY_1d.csv` | Daily closes, no dividends |
| Series 3 (stress) | `macro/shiller/shiller_monthly.csv`, `macro/fred/TB3MS.csv` | 1926 to 1962 |

## Method (short)
1. Start with a capital of 1. Buy the share w. The cost is 0.10% of the traded value.
2. Check the share on the first trading day of each month, at the close of that day. A monthly series checks at each month start.
3. If the share is more than 5 points away from w, trade back to w and pay the cost.
4. For each w from 100% to 40%, measure each series.
5. Choose the largest w whose largest fall is not larger than L on series 1 and on series 2.

Bills of series 2: each calendar day gets its part of the French RF of its month. After the last RF month, the last value.
Stress line: the return is (mean price + dividend / 12) / previous mean price - 1. The bill return is TB3MS / 12 from
1934-01 and 0% before (the store has no bill rate for 1926 to 1933). TB3MS is a discount rate, a little below the yield.

## Outputs
Text only. For each series and w: return a year, volatility, largest fall with the peak, trough and recovery dates,
longest time below a peak in months, worst 12 months (series 2: 252 closes), trades (the start is one), and the return
at 100% minus the return at w. Then the chosen w, or the statement that no w meets L.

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
| Code | `rust/src/trading/base_sleeve.rs` |
| Command | `fa trade base-sleeve --max-fall L --cache data/raw` |
| Tests | `rust/src/trading/base_sleeve_tests.rs` |

## Review status
Not reviewed.
