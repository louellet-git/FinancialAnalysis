# A-118: the size of a name of the sleeve dcf-stocks, and the skip at list time

Updated: 2026-12-01. Commit: set at the merge.

## Choice
- A name with `fractionable = true` (`GET /v2/assets/{symbol}` on the paper host): a fractional quantity in a limit day order,
  `weight x sleeve value / price`, rounded DOWN to 4 decimals.
- A name that is not fractionable, whose flag cannot be read (fail closed), or whose fractional order the broker rejected on an
  earlier time of the same firing (6 g amended: the whole-share order follows at once, and the rest of that day is in whole shares): whole
  shares, the NEAREST whole number, rounded down when the nearest is above 5% of the sleeve.
- The rest of a name's weight stays cash. There is no second pass for leftover cash.
- A name that is not tradable, or not fractionable with one share above 5% of the sleeve, is skipped when the LIST is made
  (`fa algo targets --check-assets`, then a rerun of `fa dcf sleeve --exclude`; rule 1(e) of the rule file: the next name enters).
  The order code never picks a replacement: such a name at order time gets no order and an ALERT line. No 7.5% skip in the code.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Algo engine, sleeve dcf-stocks | `rust/src/trading/algo/targets.rs` | `target_qty`, `size_rule`, `FRACTION_DECIMALS`, `MAX_WEIGHT`, `untradable_reason`, `check_list`, `plan` |
| Envelope | `trading/algo/envelope.toml` | `fraction_decimals`, `max_name_pct_at_rebalance` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Whole shares rounded down for every name (the first brief) | Replaced by 6 g: fractional limit orders keep each name near its weight |
| Skip a name above 7.5% of the sleeve in the order code | The rule file has no such dated rule; the skip belongs to the list (Fundamental Research and Quality and Risk, 2026-12-01) |
| Spread the leftover cash on the other names | Quality and Risk, 2026-12-01: no second pass; the scorecard shows the cash share and the excess scaled to the invested share |

## Why this choice
Control 6 g of `docs/QUALITY-STANDARDS.md` section 8 (Quality and Risk, 2026-12-01, PR 398 and PR 400). The Alpaca fractional page
(read 2026-12-01, `docs/DATA-SOURCES.md`) permits limit day orders, and its last note says market orders only: the first build
records which rule applied. Rounding down never buys more than the weight; the nearest whole share keeps a costly name near its weight,
and the 5% bound holds.

## Effect on the result
Not measured. The cash part lowers the return of the sleeve against a fully invested benchmark; the scorecard reports the excess also
scaled to the invested share.

## Who decided and when
Quality and Risk (6 g, 2026-12-01) and Fundamental Research (the skip at list time, 2026-12-01); built by the Head of Quant Research.

## When to examine it again
After the first build (the journal shows if the fractional limit orders are accepted), and at each change of the Alpaca fractional page.
