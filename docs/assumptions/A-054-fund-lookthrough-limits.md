# A-054: limits and dependence of the look-through value of an ETF

Updated: 2026-12-23. Commit: 5b3dc599, and the changes after its review (not committed when this was written).
The limits were not registered in git before the run: one commit holds design, code and result.

## Choice
| Name | Value |
|---|---|
| Smallest covered share for a fund value (`COVERED_MIN`) | 75% of net assets |
| Range | two limits: full dependence, and independence (central limit, centred on the sum of the means) |
| Written options, market value (`WRITTEN_OPTION_MAX`, added after the review) | 0.1% of net assets |
| Derivative notional plus short lines (`DERIVATIVE_MAX`) | 5% of net assets |
| Long lines that are not equity, cash or derivative (`OTHER_MAX`) | 10% |
| Long investments that are not cash (`LEVERAGE_MAX`) | 105% |
| Equity lines, smallest (`EQUITY_MIN`) | 50% |
| A negative model value of a holding | counts as 0 |

## Where used
| Model | File | Parameter name |
|---|---|---|
| Fund look-through | `rust/src/dcf/fund_value.rs` | the constants above, `value` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Covered share limit 50% or 90% | At 50% half of the answer is the market value. At 90% no fund with banks, insurers and REITs at their weight in the S&P 500 can pass. Written after the first IVV run. |
| Written options: contracts x multiplier x strike | The field for the size of a contract is not verified on a real report. The market value needs only the sign or the word "Written". |
| One range: the sum of P10 and P90 | It is the P10 to P90 only when all holdings move together. |
| Independence band around the sum of the P50 (first text of the design) | With many independent holdings the sum goes to the sum of the means. The band was wrong. |
| A correlation matrix of the holdings | No estimate that does not use prices, and more than a first version needs. |

## Why this choice
Judgements. No limit is set from the price of a fund. The 75% was chosen before the IVV report was fetched and before
any run, with an expectation of 75% to 80% for an S&P 500 fund from general knowledge; 80% was also considered (design
page, "Order of the work"). The 0.1% was chosen after the review: a one-month call on a whole portfolio is worth far
more than that at its start (general knowledge, not measured). The covered share: a part (1 - c) counts at the market value;
if its true ratio differs from the covered ratio by d, the error is (1 - c) d. The two limits of the range are not a
forecast: the true dependence is between them for positive correlation. Model errors that are common to all holdings
(one discount rate method, one growth fade) are a reason to read the full-dependence limit.

## Effect on the result
IVV on 2026-12-23 (`analysis/priors/fund_lookthrough_result_2026-12-23.md`): value / net asset value 0.651; full
dependence 0.281 to 1.616; independence 0.724 to 0.906. The covered share is 85.8%, so the 75% limit does not bind.
URA has 6.5% on 2026-12-01, so each limit between 7% and 100% gives the same answer.

## Who decided and when
The agent of ticket `T-20261119-evaluator-etf-fund`, 2026-12-23. Not reviewed.

## When to examine it again
When banks or insurers get a model, when a fund is between 65% and 85% covered, or when a fund with a hedge or a
futures position above 5% is needed.
