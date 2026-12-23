# REIT model: a dividend from funds from operations (FFO)

A screen, not for a decision. Off by default. It FAILED its point-in-time test on 2026-12-23: the four coverage cells pass, but for 1 year the median is not better than "FFO stays" (`analysis/priors/reit_value_model_result_2026-12-23.md`).
Design: `analysis/priors/reit_value_model_design_2026-12-23.md` (section 8 wins). Records: A-051, A-052.
Code: `rust/src/dcf/auto_reit.rs` (model), `rust/src/dcf/auto_reit_cli.rs` (test).

## Commands
```bash
fa dcf auto TICKER --rules reit_model=1                 # the value of one equity REIT
fa dcf pit --template reit --counts-only --date DATE    # the set on a date
fa dcf pit --template reit --simulate --out FILE        # the strength of the test; no score
fa dcf pit --template reit --score --simulation FILE    # the score, after the review of FILE
```

## Purpose
`fa dcf auto` has no model for the template `reit`. Depreciation of real estate is not a cash cost, thus
net income and free cash flow give a wrong picture. The maintenance capex is not in the SEC facts, thus
the model has no adjusted FFO. It values the dividend.

## Equations
- `FFO = I + s (D - G + M)`; `f = FFO / diluted shares`
- `f(t) = f(t-1) (1 + g(t))`, `g(t) = mu + c(t) + e(t)`, t = 1 to 10
- `V = sum p f(t) / (1+k)^t + p f(10) (1+gT) / (k-gT) / (1+k)^10`

| Term | Meaning |
|---|---|
| `I` | Net income to common; else net income less preferred dividends |
| `s` | Common equity / (common equity + noncontrolling interest); 1 with no noncontrolling interest |
| `D` | Total depreciation; else Schedule III; else `depreciation` |
| `G` | Gain on property sales and on disposals in discontinued operations |
| `M` | Real estate impairment; else asset impairment; else long-lived asset impairment |
| `mu` | Median growth of `f` of the set, all fiscal years on the date |
| `c` | Median growth of one year less `mu` (years with 10 values or more). A path takes consecutive years, circular |
| `e` | Growth of a company less the median of its year, drawn from all years |
| `p` | Own median of dividend / `f` in 3 years, inside the class P10 and P90, not above 1 |
| `k` | 10-year zero yield + beta x 4.41% |
| `gT` | The lower of `mu` and the long-run growth of A-001 |

The dividend of one share is the paid tag, else the declared tag, else the common total for each diluted share.
A year with sale proceeds above 1% of total assets and no gain tag has no FFO.
No value: `f` of the last year not above 0; fewer than 3 years of `f` and dividend; `k - gT` below 1 point.

## Outputs
P10, P50, P90, the value at the means, the value at `k` - 1 and `k` + 1 point, and two checks:
- Net asset value `(E / c - debt - preferred - noncontrolling + cash) / shares` for `c` = 5% to 8%.
  `E` = net income with noncontrolling interest + interest + tax + D - G + M. The model chooses no `c`.
- The `c` that the price implies. It is a measurement. The price is not an input.

A warning shows when `f` of the last year is more than 50% from the median of the last 3 years.

## Test
The pass rules are in sections 8 and 9 of the design. First, `--simulate` shows if the test can separate a
correct model from four wrong ones. `--score` reads the limits from that record.

The simulation ran two times on 2026-12-23. Run 2 decides.

| Run | True world: common shocks | Correct model passes | Highest wrong model | Record |
|---|---|---|---|---|
| 1 | 2009 to 2015 in sequence, circular | 95.1% | 0.7% | `analysis/priors/reit_value_model_simulation_2026-12-23.txt` |
| 2 | Blocks of 3 years, starts 2009 to 2013 | 55.5% | 3.4% | `analysis/priors/reit_value_model_simulation_run2_2026-12-23.txt` |

Run 1 was too good: each simulation had all 7 shocks. In run 2 the limits are the design limits and the
test can decide. The result is near the 50% line. With the common shocks 2 times their size, a correct
model passes in 29.2%. The years before the first cut hold the crash of 2009 (-15.5%) and 2010 (-9.7%),
and no crash after 2010. In the simulation the true model and the tested model have the same numbers,
and the dividend is `p f`.

## No value
The written tax rule of the set takes out CCI, SLG, DHC, GNL and NHP: their tax base over 3 years (net
income + depreciation + tax) is small or negative. These names get "no value". This is not a fail of the
model. The set has 88 names on 2026-12-23.

## Limits
- The FFO is made here. No reported FFO can check it. It omits joint ventures.
- The lists hold the names of today (survivor bias).
- Mortgage REITs and timber REITs are not in the set.
- The mapping uses later restatements for the estimates.
