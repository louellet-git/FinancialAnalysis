# A-038: The widths of the growth draws come from P10 and P90 of the calibration data

Updated: 2026-11-30. Commit: the pull request of the T1 width (branch `claude/t1-middle`).
Status: decided 2026-11-30 at the model-change gate (ticket `T-20261121-blind-projection-test`, part C).

## Choice
Default: `band_q` on (`--rules band_q=1`).
Each normal draw of the revenue growth (the shock, the company mean, year 1) has its standard deviation times the
shape ratio of its size cell: (P90 - P10) / (2.563 x the standard deviation) of the same calibration sample (the within
residuals for the shock; the company means for the company mean). The weight of the history, the company mean, the
level term and the acquisition charge do not change. A cell with fewer than 20 values, or a table with no ratios, has
the ratio 1. The ratios are in the table file (`shape = [shock, means]` of each `[cell.growth]`). No number is tuned:
2.563 is the distance from P10 to P90 of a normal distribution in standard deviations.
A stopgap of the table (the gate of 2026-11-30): the ratios of the file come from `fa dcf calibrate` on store 2d4619d
(2096 companies); the other numbers of the file are of 2026-11-19 (996 companies). This mixed vintage stays until the
table is estimated again, which is a separate decision on the centre (a new table lowers the growth mean of small and
mid caps by 2 to 5 points). A test of `fa dcf pit --cut` uses one table of one data for both.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/auto.rs` | `Rules.band_q` (default `true`) |
| Parameter table | `rust/src/dcf/calibrate.rs`, `analysis/priors/process_priors_2026-11-19.toml` | `Ar1Params.shape` |

## Alternatives considered
Half 0 of the cut 2015 (development, `T-20261121-blind-projection-test`): the weight of the history (1 or 0), the
prior weight of the shock size (0 or 100), the floor of a falling base year (off), a spread of the company means from
the quartiles (`tau_robust`), the growth level of the base year (`level_last`), no level term. Each was rejected on its
cells (the ticket has the numbers): two errors that cancel, a change of the weight that breaks the free cash flow
through A-002, or an effect too small.

## Why this choice
The outputs of the model are P10 and P90. The growth data have fat tails: on the scale of the band, the ratio of the
10th to the 25th percentile of the real values was 2.3 to 2.5 (a normal distribution: 1.9). A normal draw with the
correct variance is then too wide at P10 and P90. The ratio is measured on the calibration years, not on the test.

## Effect on the result
NOT BLIND: the rule was chosen on the cut 2015, half 0, from about 6 candidates (about 12 development runs); the pair
with A-010 failed the one-time score of 2011 to 2014; the periods below were designed after that, and the
development years (2015 and later) cover the base years of 2017 and 2020 and a part of 2014. These numbers are not a
pass of T1.
`fa dcf pit --cut Y --base-to Y+2`, `band_q` alone, rows "all", store 2d4619d, revenue at T+1 / T+2 / T+3, below P10 /
inside / above P90: 2014 8.8/83.6/7.6, 10.1/79.8/10.1, 7.8/82.9/9.3 (main at T+1: 6.8/86.6/6.6); 2017 12.0/81.7/6.4,
11.8/77.8/10.4, 8.3/80.0/11.7 (main: 9.2/85.5/5.3); 2020 5.7/77.5/16.9, 6.3/77.9/15.8, 4.7/84.2/11.2 (main:
4.3/81.8/13.9). The revenue cells of 2014 and 2017 are inside the T1 band rule; 2020 fails by the tails (a common
effect of the years after 2020 in the centre). The free cash flow low tail is not changed by the rule (16% to 20%).
The shipped table (`fa dcf pit` with no cut, all base years, in sample): revenue 8.4/82.1/9.5, 10.2/78.7/11.1,
8.8/81.9/9.3 with the rule; 6.6/85.5/7.9, 7.6/83.6/8.8, 6.0/87.0/7.1 without it.
The value at the means does not change (the means do not change). The P50 of the paths moves (the gate, `fa dcf
screen` on 393 S&P 500 tickers: median P50 +5.7%, width of P10 to P90 -14%, the share of paths below the price -0.5
point), because a narrower draw of a log process moves its median.

## Who decided and when
The Head of Fundamental Research proposed it; the Head of Staff sent it to the model-change gate (system decisions,
delegation of the person of 2026-11-30); the Head of Quality and Risk decides at the gate.

## When to examine it again
When the table is estimated again (the ratios change with the data), or when the free cash flow or the revenue band
fails in a new period that is not a common year effect.
