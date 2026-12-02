# Refactoring evidence, 2026-12-02

Ticket: `T-20261202-refactor-evidence` (chain row RF). Owner request: "a refactoring of the code base to improve
from a forward looking perspective". Goal: each change that the next months need costs less to make and to gate.
This page changes no code. Quality and Risk gates it. The Head of Staff decides the start of stage 1.

Next months: (1) M2 version 6 on all SEC filers (`rust/src/dcf/walkforward.rs`, `wf_power.rs`, the float proxy and
universe branches); (2) three paper sleeves with no model (`rust/src/trading/algo/`); (3) the insurer book; (4) price
pages on request; (5) one model that a rule can pin without an old binary.

All commands run from the repo root on `origin/main` (413 first-parent commits since 2026-11-18). Test and build times
are the known values from the task. I did not time a build.

## 1. Evidence

| # | Fact | Command |
|---|---|---|
| E1 | `rust/src` has 136,834 lines, `rust/mapcheck/src` has 10,873. 13,287 lines are in files named `*tests*.rs`. About 2,000 `#[test]` in 163 files. | `find rust/src -name '*.rs' \| xargs wc -l`; `grep -rn '#\[test\]' rust/src rust/mapcheck/src rust/tests \| wc -l` |
| E2 | Four files have more than 2,000 lines: `trading/algo/paper.rs` 9,976; `dcf/auto_attribute.rs` 2,319; `dcf/walkforward.rs` 2,295; `dcf/wf_power.rs` 2,181. Module sizes: `dcf` 37,749; `trading` 26,246; `market` 17,172; `portfolio` 11,318. | same, `wc -l` by folder |
| E3 | In `paper.rs`, `mod tests` starts at line 5242: about 4,735 lines (47%) are tests. The code part has nine banner sections (transport line 90, limits 208, broker state 513, sleeve ledger 910, adjustments 1133, option state 1486, hook 1670, run start 3802). In `walkforward.rs` tests start at line 1574 and in `wf_power.rs` at 1573. | `grep -n '^#\[cfg(test)\]\|^// -----' rust/src/trading/algo/paper.rs` |
| E4 | The lib is one crate (`financial_analysis`) plus the `fa` binary. The workspace has two own crates (`financial-analysis`, `mapcheck`) and 124 packages. Any change in `rust/src` rebuilds the whole lib. | `cargo metadata --manifest-path rust/Cargo.toml --format-version 1` |
| E5 | Known times (not measured by me): release build 3 to 4 min at `-j 2`; test build about 10 min (`[profile.test] opt-level = 3`); lib suite 75 to 220 s. | the task text |
| E6 | Change coupling, 377 commits that touch `rust/` since 2026-11-08. Top files: `main.rs` 48, `trading/algo/paper.rs` 29, `dcf/auto_tests.rs` 26, `dcf/auto.rs` 26, `lib.rs` 25, `trading/algo/cli.rs` 23, `dcf/mod.rs` 22, `dcf/cli.rs` 22, `market/mod.rs` 19. | `git log --since=2026-11-08 --name-only --format='C %h' -- rust` and a count script (scratch, not in the repo) |
| E7 | Top pairs: `auto.rs`+`auto_tests.rs` 23; `lib.rs`+`main.rs` 22; `dcf/cli.rs`+`dcf/mod.rs` 20; `algo/cli.rs`+`algo/paper.rs` 18; `main.rs`+`market/mod.rs` 15. The pairs with `main.rs`, `lib.rs`, `mod.rs` are registration, not logic. | same |
| E8 | A new data set touches its own file plus three shared files. Examples: PR 12c4e7a (`commodity.rs`) 6 files, with `main.rs`, `market/mod.rs`, `hostnet.rs`, `README.md`. 3fcf1f3 (`spf.rs`) 5 files, with `main.rs`, `market/mod.rs`, `hostnet.rs`. 9e566ac (`fund_holdings.rs`) 3 files. 4973d62 (`imf_pcps.rs`) 6 files. `hostnet.rs` needs one new group line for each new host. | `git show --stat <commit> -- . ':!docs' ':!PLANNING' ':!chiefs' ':!analysis'` |
| E9 | A new sleeve touches many files. PR 417 (sleeve 3): 13 files, 8 in `trading/algo/` (`cli.rs`, `paper.rs`, `targets_run.rs`, `targets.rs`, `source.rs`, `scorecard.rs`, `lock.rs`, `mod.rs`) and 2 tomls. PR 385 (G5, sleeves at the same time): 10 files, 3 in `algo/`, 3 tomls. PR 364 (JST reader): 9 files. | `git diff --name-only <pr>^1 <pr>` |
| E10 | The two open branches already meet at shared files: `claude/sec-float-proxy` changes `dcf/cli.rs`, `dcf/mod.rs`; `claude/gone-return-hole` changes `market/mod.rs`, `market/universe_cli.rs`. Each adds about 400 to 560 lines in new files. | `git diff --stat origin/main...origin/claude/sec-float-proxy -- rust` |
| E11 | `main.rs` has 42 `Some("...")` arms. Most have the same three lines: run, `Ok(code)`, `Err(usage_error)`. | `grep -c 'Some("' rust/src/main.rs` |

### Duplicated logic (file:line)

| Part | Copies | Note |
|---|---|---|
| Days from a civil date | `curve.rs:42`, `macro_test/data.rs:17`, `trading/calendar.rs:8`, `usage.rs:503`, `mapcheck/src/dates.rs:4` | `mapcheck::dates` is the canonical module. `walkforward.rs` and `wf_power.rs` already use it. |
| Civil date from days | `curve.rs:51`, `macro_test/data.rs:27`, `trading/calendar.rs:19`, `usage.rs:512` | same |
| `add_days` | `dcf/backtest.rs:53`, `report/figs.rs:215`, `market/price_source.rs:136` | three return types |
| Weekday and weekday lists | 9 `fn weekday*` in `curve.rs:93`, `futures/mod.rs:107`, `sync/calendar.rs:21`, `trading/calendar.rs:33`, `macro_test/data.rs:76`, `market/price_cache.rs:107`, `market/options_cli.rs:321`, `dcf/auto_premium_tests.rs:98` | |
| Median | 8 copies when measured (7 in `rust/src`, plus `rust/mapcheck/src/summary.rs:9`); 9 on main after PR 427 (`market/universe_hole.rs:240`): `dcf/assumptions.rs:206`, `auto_implied.rs:570`, `market_jst.rs:316`, `auto_attribute.rs:1123`, `fit.rs:302`, `trading/pricecheck.rs:428`, `market/option_arb.rs:219`, `mapcheck/src/summary.rs:9` | The semantics can differ (sort order, NaN, even count). |
| Mean | `dcf/stats.rs:45`, `trading/stats.rs:41`, `trading/pricecheck.rs:412`, `portfolio/calibrate.rs:365`, `billdiag.rs:99` | |
| Option parser `opt(args, name)` | `dcf/walkforward.rs:1390`, `wf_power.rs:1399`, `calib_report.rs:29`, `auto_returns.rs:356`, `auto_pit.rs:976`, `portfolio/cli.rs:105`; `mapcheck/src/pre2009.rs:330` has `arg_value` | |
| `git(dir, args)` | `dcf/walkforward.rs:1410`, `portfolio/harness.rs:253`, `board_check.rs:226`, `selftest.rs:468` | |

Not duplicated: Spearman and ranks (one copy, `dcf/auto_returns.rs:206,226`). The HTTP client and the SEC contact (one
copy, `mapcheck/src/http.rs`, used by 29 files; no `curl` call). `wf_power.rs` imports from `walkforward.rs`, so the cut
and window logic is shared. One small pair stays: `walkforward.rs:451` `window_end` and `wf_power.rs:684` `synth_day`
do different jobs.

Commands: `grep -rn 'fn days_from_civil\|fn add_days\|fn median\|fn opt<' rust/src rust/mapcheck/src`.

### The score key

`rust/build.rs` hashes all of `src`, `mapcheck/src`, the variable list and the manifests, except the 18 paths of
`rust/score_key_exclude.txt` and files with `tests` in the name. A script that applies this rule to the files of each
commit (same log as E6) gives: 235 of 377 commits (62%) that touch `rust/` change the key. 44 of the 235 touch only
`trading/algo/`, `sync/`, `dcf/walkforward.rs` or `dcf/wf_power.rs`. Each key change forces a panel rebuild (230 s,
board row B2). `lib.rs` (25 commits) and `market/mod.rs` (19) change the key for each new module line. The inline
`mod tests` of `paper.rs` is in the key (the file name has no "tests"). The stock sleeve needs the old commit `b6109ad`
(`rust/src/dcf/sleeve.rs:26`, `PINNED`): the pin is a commit, not a key. I did not run the import walk of the guard
test (`portfolio/panel.rs:928`), so the reach of the score is not proved here.

## 2. Stages, in order of value against cost

**Stage 1. A narrower score key.**
Changes: `rust/score_key_exclude.txt` only. Candidates: `src/trading` (the algo and paper code), `src/sync`,
`src/dcf/walkforward.rs`, `src/dcf/wf_power.rs`, and the new float proxy and universe files. Makes cheaper: gating
of every sleeve, M2 and data change (E6, key section: at least 44 of 235 key changes go away; the sleeve work of the
next months is mostly in `trading/algo/`). Risk: a wrong entry hides a real change of the score. The guard test
`the_score_reaches_no_module_of_the_exclude_list_of_the_key` fails when the score reaches a listed module. One panel
rebuild (230 s) follows, because the key value changes once. Time: after the build of 12-04 and before the version 6
freeze, so the key does not change twice. Proof: the guard test passes; after the rebuild `fa portfolio panel` gives
the same scores (the panel file differs only in the key field); `fa dcf drivers IBM` seed 7 gives $83.84 / $151.84 /
$258.03; both suites pass with the same test count.

**Stage 2. One copy for the date helpers, the option parser and the median.**
Changes: the 5 date copies (E-table) call `mapcheck::dates` (thin wrappers where the type is `i32` or `u32`); the 6
`opt` copies become one `pub(crate)` function; the medians that have the same semantics become one function in
`dcf/stats.rs` (check each by diff first; a copy with a different rule stays and gets a name that says so). Makes
cheaper: every new report command (price pages, M2 version 6, the insurer) starts from one tested helper, and a date
bug is fixed once. Risk: a copy differs in an edge case (even count, NaN, a leap day). Rule: replace a copy only when a
test shows the same output on the same inputs. Proof: both suites pass; `fa dcf drivers IBM` seed 7 unchanged; the M2
record page (`analysis/priors/walkforward_record_2026-12-01.md`) and the sleeve backtest page
(`analysis/priors/sleeve_backtest_2026-11-30.md`) regenerate with no diff when the cache is present
(`fa dcf walkforward`, 166 s).

**Stage 3. Move the tests out of the large files, then split `paper.rs` along its banner sections.**
Changes: step 3a moves `mod tests` of `paper.rs` (4,735 lines), `walkforward.rs` (720) and `wf_power.rs` (610) to
`paper_tests.rs`, `walkforward_tests.rs`, `wf_power_tests.rs`, the pattern that `dcf/sleeve_tests.rs` already uses. A
file with `tests` in the name is not in the score key (build.rs). Step 3b splits the code of `paper.rs` (about 5,200
lines) along the existing sections into transport, limits, broker state, sleeve ledger and adjustments. Makes cheaper:
the next three sleeves (E9: `paper.rs` 29 commits, with `cli.rs` 18 times) edit smaller files and have fewer merge
conflicts; a review reads a file. Risk: medium for 3b. `paper.rs` is the only file with order code, and the tripwire
`no_order_code_in_the_repo` and the controls 0 to 8 name that file. 3b needs the tripwire to cover the new files first,
and Quality and Risk must pass it. Do it between sleeve PRs, not while a sleeve branch is open. Proof: the sorted list
of test names (`cargo test --manifest-path rust/Cargo.toml -- --list`) is the same before and after; both suites pass
with the same counts; `fa algo` dry run prints the same text on the fixture of its tests; the tripwire passes.

**Stage 4. One short form for the `main.rs` command arms.**
Changes: `rust/src/main.rs` only: one helper for the three repeated lines of E11, so a new command is one line. Do not
add a registry layer. A check list for a new data set (own file, `market/mod.rs`, `main.rs`, `hostnet.rs`, the
data-source table, the sync list) goes in `docs/ARCHITECTURE.md`. Makes cheaper: E6 and E8, `main.rs` is the most changed
file (48) and two open branches edit the neighbours (E10). Risk: low; `main.rs` is out of the score key. Proof: both
suites pass; `fa --help` and one command from each arm group give the same output and the same exit code.

**Not proposed now: a model that a rule can pin without an old binary.** A narrower key (stage 1) helps, but the pin
stays a commit because the dcf engine changed (PR 333). To keep a model version in the code needs a design page first,
since it adds a layer and may touch a number of record. I ask the Head of Staff to open that as its own ticket after
the version 6 freeze.

## 3. Conditions of the gate (Quality and Risk, 2026-12-02, PASS-WITH-CONDITIONS)

1. Each stage is its own pull request and has its own code gate. A stage that changes behaviour is not a refactoring, and it stops.
2. Stage 1: the key may leave out a file only if the import-walk test proves that no score path reads it. Add a test that changes a
   left-out file and shows that the panel hash does not change, and a test that changes a kept file and shows that it changes. The new
   key marks a panel that was built before stage 1 as old: it is not used again silently.
3. Freeze and blind read: no stage touches `rust/src/dcf` (the engines, `walkforward.rs`, `wf_power.rs`, the panel) between the version 6
   code gate and the blind read of record. Do those stages before the code gate or after the blind read.
4. Trading code: no stage touches `rust/src/trading/algo` before the first build of the dcf-stocks sleeve and its extra days are done
   (after 2026-12-09) and the first option position is closed (expiry about 2026-12-21). Stage 3b (the split of `paper.rs`) needs the
   order-code tripwire to cover the new files first, and it is an order-code gate.
5. Stage 2: each replaced copy keeps its own tests and gets a test of equal output on the old inputs. A date helper that differs in an
   edge case (a weekend, a holiday, a two-digit year) is not "the same" until a test shows it.

## 4. What I could not measure

- Build and test times: I took the known values and ran no build (no `-j 2` run, no timing).
- Which commits change the score itself: the key count is an upper bound. It uses the build.rs rule on the files of each
  commit, not the real import walk.
- The count is of commits, not of pull requests. Many commits are inside a pull request, so the pull request count is
  lower. The 377-commit window starts 2026-11-08; the repo has 1,753 commits.
- The two new branches are only counted by diff size; I did not build them.
- The proof numbers (M2 page, panel, power page) need `data/raw` on the machine that runs the stage.
