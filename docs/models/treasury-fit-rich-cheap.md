# Model: Fitted Treasury curve and the rich and cheap measure

Updated: 2026-12-23. Commit: 867d30c3.

## Purpose
WARNING: a residual is a model residual, not a trade. The data have no repo rate, borrow cost, tax or
executable quote (`docs/HIDDEN-ASSUMPTIONS.md` #112, `rust/src/richcheap.rs` ).

The model fits one smooth discount curve to the end-of-day prices of the Treasury notes and bonds of one
date. The difference of each security from the curve, in yield, shows which security is rich or cheap
against the others. `fa recon bonds` is a second, simpler check: it bootstraps the Treasury par curve and
lists observed minus theoretical price for bills, notes and bonds, and one comparison with the HQM corporate curve.
For a person who studies Treasury pricing. It is not an input of a DCF.

## Inputs
| Input | Source | Note |
|---|---|---|
| Prices | `data/raw/prices/fedinvest_<date>.csv` (FedInvest end of day) | Bid-side clean price. No volume, no time of day. |
| Par curve | Treasury par yields of the date (`fa.curve`) | Only for `fa recon bonds`. |
| HQM spot curve | Treasury HQM files, `data/raw/bonds/treasury_hqm/` | Only for the corporate comparison. |
| Spread of bucket A | Damodaran table in `rust/src/bonds.rs` | Only for the corporate comparison. |
| Public reference data | New York Fed and Fiscal Data files | Only for `fa recon explain`. |
| GSW curve | `data/raw/rates/gsw_feds200628.csv` | Comparison table of `rich-cheap`. |

## Method (short)
1. Select notes and bonds with a life of 3 months or more (A-103). Bills, TIPS, FRN, callable and zero coupon are out.
2. Each security has cash flows, accrued interest and the weight `1/(dirty x duration)` (A-101).
3. Fit an NSS curve (A-100) by Levenberg-Marquardt from 3 starts of a grid (A-104).
4. Repeat the fit with the far securities left out, 3 passes (A-102). The curve of the last fit is the result.
5. Residual = observed yield minus fitted yield, bp. Plus is cheap, minus is rich.
6. Cost of one leg: tick or bid-ask (A-106). The z-score uses the 20 nearest securities; the group is a label (A-107).
7. A candidate has a residual above cost and fit RMSE, `|z|` of 2 or more (A-105).
8. `fa recon bonds` bootstraps the par curve (A-108), prices each instrument, and compares HQM with zero plus the A spread (A-109).
9. `fa recon history` fits each cached date and measures persistence (A-250).
10. `fa recon explain` regresses the residual on public features (A-251).

## Outputs
- `rich-cheap`: a CSV (`data/recon/richcheap_<date>.csv`) with the residual, `z`, cost, group, side and candidate flag, and a summary.
- `bonds`: a CSV and a curve node file (`data/recon/bonds_<date>.csv`, `_curve.csv`) and the largest 12 differences.
- `history`: autocorrelation, half-life and reversal; the panel CSV (`data/recon/richcheap_history.csv`).
- `explain`: regression tables and a CSV (`data/recon/explain_<date>.csv`).
- `bills`: a table that tests the causes of the bill difference. It writes no file.

## Assumptions
| Record | Name | Value | One line |
|---|---|---|---|
| A-100 | NSS family | 6 parameters | Few parameters, same family as GSW. |
| A-101 | Fit weight | 1/(dirty x duration) | One yield observation for each security. |
| A-102 | Outlier rule | 3 passes, 4 sigma, floor 0.5 bp | One bad price must not move the curve. |
| A-103 | Selection | life 0.25 y (panel 0.5 y), no bills | Coupon curve only. |
| A-104 | Start grid and tau bounds | tau 0.08 to 40.4 y | Clamp is silent. |
| A-105 | Candidate rule | above cost and RMSE, `|z|` 2 | Author choice. |
| A-106 | Cost | max(tick, bid-ask) | Bucket median if no bid-ask. |
| A-107 | z neighbours and groups | 20 securities, 1.25 pt coupon | Group is a label only. |
| A-108 | Par curve conventions | monotone convex, T+1, BEY bills | Re-creation of the Treasury method. |
| A-109 | HQM test | A spread, 0.78 points | One flat spread for all tenors. |
| A-117 | Lasting residual rule | 38 dates, 90% same sign, above cost and 1.9 bp | Author choice, no study. |
| A-250 | History measures | lags 1, 5, 10; 10% extremes | Raw and within values differ much. |
| A-251 | Explain regression | 10 features | Association, not cause. |

## Lasting residuals (`fa recon history --lasting`)
It fits each stored price day and lists each security that meets the rule A-117. It reads only
`data/raw/prices/`, makes no request and writes no file. `--to D` reads no file after `D`.
Each row has the CUSIP, maturity, days, share of the same sign, mean residual, mean cost, standard
deviation, half-life and group (the label at the last date). The half-life is of the deviation from the
own mean, from the lag-1 coefficient; `-` if `phi` is not in (0, 1).

Result on 58 days (2026-08-27 to 2026-11-19): 60 of 340 securities are lasting: 29 rich, 31 cheap.
Groups: old 30-year bond 9, low coupon 13, high coupon 5, recent issue 1, near coupon date 2, other 30.
The 10 largest are rich (5.1 to 14.6 bp): 30-year bonds of 2036 to 2040.
The step 2 note says 61: its script rounds the share, and the code does not (91282CAU5 has 89.7%).

## Limits of the lasting rule
- A lasting residual is a candidate after cost, not a trade. The command sends no order.
- 58 days, one regime. The rule values are set on the same days that they score (A-117). No unit-root test was run.
- The cost is one leg. A round trip is about two legs. Repo, borrow fee and tax are not in the data.

## Limits
- A candidate is a security to study. It is not an arbitrage and not a trade (`richcheap.rs` `LIMITS_ALL`).
- Do not use prices as executable quotes: they are end-of-day bid prices.
- A residual is a price gap plus model error. Fit RMSE is 1.46 to 2.50 bp (mean 1.90) over 58 days; 2.77 bp for 10Y to 20Y on 2026-11-18.
- The residual of a security is mostly a fixed level for that security. The part that is left, after the mean of the security is removed, lasts about 1 to 3 days (note step 2, section 3.3).
- The bonds that stay rich are the original 30-year bonds of 2036 to 2040. They can be a group effect. The cause is not tested, because `fa recon explain` was not run (the New York Fed files are not in the store).
- Bills of 6 months and more price rich against the note curve. `fa recon rich-cheap --dates D1,D2,... --bills-by-bucket` gives this table from the stored price files. Over the 58 days, the date means are negative on each date: 6 to 11 months -9.3 bp (-12.3 to -6.6), 11 months and more -7.7 bp (-15.0 to -1.6, one bill on the 3 dates of the step 2 note). The cause is not tested.
- `fa forwards check --stats --from-store` gives GSW par minus Treasury par by tenor from the stored files. From 2026-01-02 to 2026-11-13 (218 days) the mean at 1Y is +8.5 bp (standard deviation 2.6 bp).
- HQM test: a flat spread does not fit the term structure. On 2026-11-18 the gap is -60 bp (1Y) to +56 bp (30Y) (A-109).
- The data are 58 days of prices of 2026. No other regime.
- Network: `bonds` downloads a FedInvest file that is not cached. `explain` downloads reference files that are not cached.
- Network: `rich-cheap` uses `forwards::load` (`rust/src/forwards.rs`) for its comparison table. It downloads the GSW file when the cache is older than 12 hours. With `FA_CACHE_ONLY=1` it uses the old file.
- `fa recon explain` did not run on 2026-12-23: the New York Fed files are not in the store.
- Backtest: none applies, because the model is a daily check of one price set. It moves no value with history and it does not forecast.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/`: `fit.rs`, `curve.rs`, `recon.rs`, `richcheap.rs`, `history.rs`, `billdiag.rs`, `explain.rs`, `refdata.rs` |
| Model or parameter file | none (the values are in the code) |
| Command | `fa recon bonds\|rich-cheap\|explain [--date D] [--out FILE]`; `fa recon bills [--date D]`; `fa recon history [--from D] [--to D] [--out FILE]`; `fa recon history --lasting [--to D] [--min-dates N] [--same-sign S] [--min-abs-bp B]`; `fa recon rich-cheap --dates D1,D2,... --bills-by-bucket`; `fa forwards check --stats --from-store [--from D] [--to D]` |
| Tests | `rust/src/fit.rs`, `rust/src/recon.rs`, `rust/src/richcheap.rs`, `rust/src/history.rs` (`cargo test --manifest-path rust/Cargo.toml --lib fit`, `recon`, `richcheap`, `history`) |
| Notes | `analysis/priors/rates_recon_2026-11-20.md`, `analysis/priors/rates_recon_step2_2026-11-20.md` |

## Review status
Not reviewed. The two notes are investigation notes of ticket `T-20261120-arb-2-rates-recon`
(agent `rates-credit-quant`; gate: auditor). Their numbers come from `awk` scripts that the auditor must run again.
