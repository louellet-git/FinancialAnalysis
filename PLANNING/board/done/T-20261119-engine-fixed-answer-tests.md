---
id: T-20261119-engine-fixed-answer-tests
title: Add fixed-answer tests for the two DCF engines
area: engine
status: done
owner: merlan1996
head: fundamental
order: 8
story: E3.S4
branch:
created: 2026-11-19
acceptance: Pytest compares each engine, with randomness off, against a DCF calculated by hand, and the values agree.
merged: none of its own; the tests of T-20261119-dcf-engine-rust cover it (closed 2026-12-06, see the note)
---
Created for merlan1996 by the session of louellet-git; the owner can change it. Source: pull request #16 discussion (the owner is not sure that the engine is stable). The JNJ run already agrees with a hand DCF at driver means ($112.0194); make this a test, and add one for IBM and one for the classic engine.

Closed 2026-12-06 by the word of merlan1996 (the owner of the ticket): the tests that exist cover it.

- Driver engine, randomness off, against closed-form hand values in exact fractions (tolerance 1e-12):
  `rust/src/dcf/tests.rs`, `driver_engine_matches_exact_hand_calculation` (two test models).
- Classic engine, all standard deviations 0, against a closed-form hand value (1e-12):
  `rust/src/dcf/tests.rs`, `classic_engine_matches_exact_closed_form_with_zero_std` (two test companies).
- JNJ: the engine at the driver means against the hand DCF, $112.0194 each:
  `rust/src/dcf/runner_tests.rs`, `jnj_runner_all_numbers`.
- IBM: the published numbers (seed 7) in `ibm_headline_is_the_published_number`; the hand DCF line at
  means is in the golden output of `fa selftest golden` only.

Not built, on purpose (small value): an IBM hand check in `cargo test`, and a classic-engine test on a
real ticker. The tests are Rust, not Pytest: the repo has no Python.
