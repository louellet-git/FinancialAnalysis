---
id: T-20261206-helper-rule-differences
title: "Four helper rule differences found in RF stage 2 (no change now)"
area: engine
status: in-progress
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
