# Firing texts of the order tasks

One file for each scheduled firing of an order task (`trading/algo/order-tasks.toml`). The prompt of the firing is an exact copy of its
file. The three texts of `paper-dcf-stocks` started from the prompts that ran from 2026-12-08 to 2026-12-11.
Two later changes are in them: the stop phrase "targets_stop", and the stop phrases "a stop of dcf-stocks" and "a stop of account".

**The three firings of `paper-dcf-stocks` are off.** Before a person switches one on, its prompt must be a new copy of the file.

- To change a firing text, change the file in a pull request first. Then copy it to the schedule.
- The test `rust/src/trading/algo/firing_tests.rs` passes the command of each file through the checks of a `--send` start. Run:
  `cargo test --manifest-path rust/Cargo.toml --locked --lib trading::algo::firing`
- The test does not see the schedule. The head who makes a firing compares its prompt with the file.
- A rehearsal with no order is the same command without `--send`. It runs the same task check and admission as `--send`, before any key is
  read. It does not run the check of the session.
- `paper-spy-step-a` and `paper-spy-option-b` have no file: their firings are off since 2026-12-22, and the tasks end on 2026-12-31. A new
  task, or a renewed one, needs its files before its first firing (the test checks this).
- No file has a session id, a trigger id, a key, an account number or private data. This repo is public.
