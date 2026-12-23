---
id: T-20261223-suite-time
title: "The full test suite takes half of its processor time or less, with the same protection"
area: importer
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 0.7
story: E6.S6
branch: claude/suite-time
created: 2026-12-23
acceptance: "The sum of the test times falls by half or more on the same machine (table before and after); the list of test names is equal, except names that the pull request lists with a reason; no tolerance gets wider; each test that is made faster still fails on a planted fault."
---
Owner word, 2026-12-22 21:26 UTC: "think holistically about our system so it's efficient as can be".

**Cause, measured 2026-12-23** (`--report-time`, 4 processors, other jobs on the machine). The first 694 tests take 1,047 s in all; 10 tests take about 860 s of it:

| Seconds | Test |
|---|---|
| 190 | `dcf::runner_tests::ant_runner_price_implied_values` |
| 190 | `dcf::tests::verdict_bands_and_cases_match_python` |
| 133 | `dcf::walkforward::tests::a_tiny_end_to_end_gives_rows_with_the_dates_prices_and_returns_of_the_rules_and_a_page` |
| 129 | `dcf::walkforward::tests::the_cluster_t_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds` |
| 58 | `dcf::walkforward::tests::a_random_score_passes_v1_in_a_few_percent_of_200_seeds` |
| 53 | `dcf::auto_implied::tests::one_thread_and_four_threads_give_the_same_rows_and_two_runs_give_the_same_bytes` |
| 50 | `dcf::wf_power::tests::t10_each_statistic_moves_in_the_right_direction_with_its_input` |
| 37 | `dcf::wf_power::tests::t11_the_matching_recovers_the_known_inputs_and_searches_in_the_fixed_order_with_one_second_pass` |
| 29 | `dcf::wf_power::tests::t12_the_four_real_statistics_and_the_matched_inputs_do_not_read_the_real_ratio` |
| 25 | `dcf::wf_power::tests::t9_the_extra_strengths_lie_strictly_between_the_bracket_and_a_row_is_recovered_at_its_strength` |

Each head runs the suite for each branch, Quality runs it again, and GitHub runs it for each push (the owner pays).

**Method, in this order**
1. Find why each test is slow (a calculation that runs more than once with the same inputs, a debug check, a size that is larger than the claim needs).
2. Make the calculation shared or smaller. Keep the claim and the tolerance. For a statistical claim, write in one line why the smaller sample still tests it.
3. Only for simulations of the closed version 6 study: `#[ignore]` with the reason and the command, if step 2 is not sufficient. Quality and Risk decides on each one.
4. Do not change the CI workflow. Say in the pull request what a change of `[profile.test] debug` gives, measured (this container uses `debug = 0`).
