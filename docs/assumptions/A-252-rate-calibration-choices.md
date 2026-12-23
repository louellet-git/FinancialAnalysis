# A-252: estimators and refusals of `fa models calibrate`

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
- All fits start from the AR(1) regression with the exact map: `kappa = -ln(beta)/dt`.
- A sample with `beta` of 1 or more (unit root) or 0 or less is refused. A constant series is refused.
- CIR and CKLS refuse a sample with a rate of 0 or less.
- Vasicek `ml`: sigma divides the residual sum by the number of changes m. `ols`: by m - 2.
- Mean-reversion t: `kappa/se(kappa)` for `ml`; `(1 - beta)/se(beta)` for the other methods (A-110).
- No standard error if the Hessian is not positive definite (a warning is given).
- CKLS has no `ols`. `gmm` is only for CKLS. Ho-Lee has only `ml` and `realvol`.
- `rolling` has no default window or step. A failed window gives a row with the error.
- `frequencies` uses daily, weekly, monthly. `compare` uses Vasicek, CIR, CKLS and Ho-Lee, by `ml`, in order of AIC.

## Where used
| Model | File | Parameter name |
|---|---|---|
| `fa models` | `rust/src/ratemodels/calib.rs` | `ar1`, `vasicek`, `cir`, `ckls`, `holee` |
| Studies | `rust/src/ratemodels/rolling.rs` | `rolling`, `frequencies`, `compare` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Fit a series with no mean reversion (negative `kappa`) | Refused: the exact map gives no positive speed |
| Bias correction of `kappa` | Not in the code |

## Why this choice
The reasons for the refusals are in the error texts of the code. No reason is recorded for the other choices.
Standard statistical practice is not a study of these data.

## Effect on the result
A refusal gives no parameters. The AIC of CKLS and Ho-Lee is only close to the others (quasi-likelihood).
No sensitivity number is known.

## Who decided and when
Not known. Ticket `T-20261119-stochastic-dcf-drivers` (2026-11-19).

## When to examine it again
When the parameters go into a value or a price.
