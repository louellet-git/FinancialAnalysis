# Model: path engine

Updated: 2026-12-23. Commit: 01fea7cb (base).

Backtest: none for the engine alone. `fa dcf pit` tests the automatic model, which runs on this engine (`auto-path-model.md`).

## Purpose
The path engine makes a distribution of the value for each share. It moves each part of the cash flow year by year.
The automatic model uses it. A person can also run it on a model file that a person wrote.
This document describes the engine. It does not describe the parameters of one ticker.

## Inputs
| Input | Source | Note |
|---|---|---|
| Model file | TOML with `engine = "paths"` (`process.rs`, `PathsSpec`) | `fa dcf auto` writes one (`--write FILE`); IBM, ANT, NVDA have a hand file |
| Segments | `[[segments]]` | base revenue, growth process, optional pin of year 1 |
| Processes | `[process.<name>]` | roles `growth`, `margin`, `sbc`, `charge`, `s2c` |
| Other parts | `[reinvestment]`, `[tax]`, `[discount]`, `[rates]`, `[terminal]`, `[failure]` | a number is fixed or drawn `{ mean, std, lo, hi }` |
| Correlations | `[[corr]]` (drawn numbers), `[[shock_corr]]` (yearly shocks, with `rate`) | no entry: independent |
| Yield curve | six GSW numbers in `[rates.curve]` | the run does not read `data/` |

## Method (short)
1. Draw each uncertain number one time for each path. Apply the correlations, then cut at `lo` and `hi` (A-058).
2. For each year, move each process: a slow part (to the target) plus an AR(1) shock (A-059).
3. Revenue is the sum of the segments. Cash flow is revenue x (margin - SBC - charge).
   In the mode `sales_to_capital`, the margin is the operating margin. The engine then takes tax and reinvestment.
4. Cost of capital of the year: `w (rf + beta x erp) + (1 - w)(rf + spread)(1 - tax)`. `rf` comes from the rate model.
5. With `[failure]`, a path can fail. The company is then sold at a multiple of revenue.
6. Terminal value: Gordon form on the cash flow of year N, with the limits of A-057. The key `terminal.cap_fade`
   (`"end"` or `"last_year"`) adds the drift of the process to the target in the limit by the process. No key: the target alone.
7. Value for each share = (present values - net debt) / shares.

## Outputs
P10, P25, P50, P75, P90 of the value for each share, the mean with its standard error, and the share of the terminal value.
The share of paths where each limit cut the terminal growth. The value at the means. The mean path for each year.
The attribution (one number moves by one standard deviation) and the variance share of each group.
With a price: the share of paths below it. The same seed gives the same numbers with any number of threads.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-057 | Limits of the terminal growth | cost of capital less 2%; growth target; risk-free + margin | The growth target limit cut 57.5% of the IBM automatic paths |
| A-058 | Sampling rules | 10,000 paths, seed 7, cut after correlation | A matrix that is not positive definite is refused |
| A-059 | Form of the yearly processes | normal AR(1) shocks; terminal value on the year N cash flow | Also the engine defaults of a model file |
| A-023 | Risk-free rate | Hull-White on the GSW curve, `long_flat` | The engine default is `long`. The files in the repo write `long_flat` |

Records of the choices that the automatic model puts into the model file:

| Record | Name | Value | One line |
|---|---|---|---|
| A-001 | One long-run growth | 4.0% or the 10-year yield, if lower | A-057 can lower it on a path |
| A-060 | Dependence between the draws | only start with target | Growth, margin, rate and premium are independent |
| A-061 | Limits and short-history constants of the builder | several | Cuts on means, half-lives and ramps |
| A-022, A-025, A-026 | Premium, beta, SBC | see the record | |
| A-011, A-039 | Cost of debt, equity weight | see the record | |
| A-020 | Smaller builder conventions | several | Includes the discount timing |

The parameters of the hand files (IBM, ANT) have no records and no review of the path file.
NVDA has A-004 to A-008 for a part of its parameters.

## Limits
- A drawn number is constant for a path. A yearly shock is new each year. Do not count one dispersion two times (`HIDDEN-ASSUMPTIONS.md` #156).
- A cut at `lo` or `hi` puts probability on the bound. The cut of a yearly value does not go back into the process (#165).
- The engine has no regime and no cycle state.
- Option `sales_to_capital` has four simplifications (#162): a fall of revenue releases no capital; an unused loss has no value.
- The failure hazard is off if the file has no `[failure]` (#163).
- The rate model has no term-premium drift (#160). The curve ends at 30 years.
- The engine does not give the numbers of the driver engine for the same seed (#164).
- A path model of a ticker is not a reviewed record (#155).

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/paths.rs` (`PathEngine`), `process.rs` (model file), `pathrate.rs` (rates), `paths_cli.rs` (output) |
| Model or parameter file | `analysis/{IBM,ANT,NVDA}/driver_model_paths.toml`, or the file of `fa dcf auto TICKER --write FILE` |
| Command | `fa dcf drivers TICKER --model FILE` (`--pset`, `--freeze`, `--no-shocks`, `--sensitivity`) |
| Tests | `rust/src/dcf/paths_tests.rs` |
| Traps | `docs/HIDDEN-ASSUMPTIONS.md` #155 to #169 |

## Review status
Not reviewed. No four-step review of the engine or of a path file. The tests compare the engine with the driver engine in the limit case (#155, #164).
