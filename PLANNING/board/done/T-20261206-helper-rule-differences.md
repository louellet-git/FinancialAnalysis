---
id: T-20261206-helper-rule-differences
title: "Four helper rule differences found in RF stage 2 (no change now)"
area: engine
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 7
story: E6.S6
branch: claude/helper-rules
created: 2026-12-06
acceptance: "For each difference, Quality and Risk decides to keep both rules or to make one; a change is a change of a model rule with its own gate, its own tests and the numbers of record that it moves."
---
Decision of the Head of Staff (2026-12-06): no change now. Each is a change of a model rule; no result of record uses the
difference. Found in RF stage 2 (PRs 491 and 492):
1. `days_from_civil`: rust/src/curve.rs:42 (`if m > 2 { m - 3 } else { m + 9 }`) and rust/mapcheck/src/dates.rs:4
   (`(month + 9) % 12`). Equal for the months -20 to 14; different for a month of 15 or more or of -21 or less. Test
   `curve::tests::days_from_civil_and_the_mapcheck_copy_differ_only_for_a_month_out_of_minus_20_to_14`. A caller that can
   pass such a month: rust/src/dcf/backtest.rs `add_days` on a bad date text (no month check).
2. `add_days`, three rules for a bad date: rust/src/dcf/backtest.rs:53 (gives the input text back), rust/src/report/figs.rs:215
   (reads a bad date as day 0, 1970-01-01), rust/src/market/price_source.rs:136 (gives `None`).
3. Midpoint medians, `0.5 * (a + b)` for an even count: rust/src/dcf/market_jst.rs:316, rust/src/fit.rs:302 (with
   rust/src/richcheap.rs), rust/src/market/option_arb.rs:219. They can differ from `stats::median` (the percentile rule,
   `b - (b - a) * 0.5`) in the last bit. Test `dcf::tests::median_rf_stage_2::the_midpoint_rule_and_the_percentile_rule_can_differ_in_the_last_bit`.
4. Upper-middle medians, `v[n / 2]` with no mean of the two middle values for an even count: rust/src/market/universe_hole.rs:240
   (table 4 of `fa market universe hole`) and rust/mapcheck/src/summary.rs:9 (the rollup line of the mapcheck summary). No page
   of record quotes either table.

**Do it inside refactoring stage 4, then close.** Decision of the Head of Staff, 2026-12-22 (owner tickets of the Head of Technology).

## Result, 2026-12-23 (branch claude/helper-rules)
| Helper | One rule now | Effect |
|---|---|---|
| `days_from_civil` | `mapcheck::dates` | equal for all valid months; a month out of 1 to 12 still gives a number |
| `add_days` | `mapcheck::dates::add_days`: `None` for a bad date | the backtest skips the vintage and gives the reason; `fa report` stops and names the date; the panel leaves the row out and counts it; a utility or bank year has no label, no ROE and no payout |
| Median (midpoint copies) | `stats::median` | largest difference 2.2e-16 on the test lists |
| Median (upper middle) in `mapcheck` summary and `fa universe hole` | the true median | no change of a printed number on the 2,484 stored tickers; `fa universe hole` table 4 was not run (its cache is not here) |

Proof: 157 commands with no network, `fa dcf drivers IBM`, `fa dcf auto` for 8 tickers and `fa options check` give the same output as before.

Not changed on purpose: `dollar_volume_med20` in `portfolio/panel.rs` (9 of 2,392,044 windows differ in the last bit, and the panel file prints all digits) and
`dcf/sleeve.rs` (the paper sleeve). These places still take the upper middle value of an even list: `dcf/auto.rs` (the effective tax rate: a change can
move a value, so it needs Fundamental Research), `dcf/calibrate.rs`, `dcf/auto_returns.rs`, `trading/premium.rs`, `portfolio/cli.rs`, `macro_test/design.rs` and
`option_bars.rs`, `ratemodels/data.rs`, `volmodels/sabr.rs`, `mapcheck/src/scale.rs`. Change one only when its file changes for a different reason.
