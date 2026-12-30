# Dashboard: technology (louellet-git)
For the next session of this head: how the environment and the sources behave, and what the person
decided. Keep this file below 60 lines. Started 2026-11-20.
Dream pass: 2026-12-09 19:15 UTC (before a compaction). Hook: hook not seen (compactions of 2026-12-09 and 2026-12-22).
Team line (2026-12-09): lesson: I sent the HoS a reach count from a simulation (63, real 62) and a gain with no base
(the HoS read 4, real 12); change: tested rule below (a number of record comes from the real tree, with its base).

## Order now (Head of Staff, 2026-12-23 22:56 UTC and 2026-12-29 15:06 UTC)
1. Reviews and faults only; no budget for the rest. At most two agents at the same time. The Head of Staff reads the cost of each head and says when a mark is near.
2. Waits: the class M lines (row J1, or 2027-01-06); the weekly premium with Alpaca closes (J1); the BLS and Nasdaq reads (a person reads the terms); edinet, the data stream, the algo host (the owner).
3. The H.15 reader (`fa sync --only macro`) must change before 2027-03-31: the Board removes the package.
4. Alpaca rule of Quality (12-23): class P never on a page or in the store, class A permitted, no new class M. The 49 stored option chains are under the owner's word "Shared store, I accept" (row B1): no removal, no guard.
5. The program of main with no build: `tools/get_fa.sh FOLDER` of the store (2 s; set FA_REPO).
6. Protected: the store runs (SEC, Treasury, Federal Reserve; no price, no estimate, no CPI). The daily option save is closed (task off, do not delete it).
Done 2026-12-24: PRs 678 (no request to Nasdaq and the BLS), 685 (refactoring complete; `splits get` keeps cited rows; frozen price files). Before a move of tests: read the order tripwire in `trading/algo/source.rs`.
Done 2026-12-23: PRs 611, 634, 636 (`--live-closes`), 640 (cost view), 654 (Yahoo loaders out, date cut, test time, made-up option data).
Done 2026-12-22: PRs 571, 575, 576, 583 (B3 part 1), 587 (scale errors).
Done: M6 (v6 blind read, PR 444, TOTAL FAIL); RF stage 1 (PR 488, 8 of 131 key changes avoided); RF stage 2
(PRs 490-492; 4 findings in T-20261206-helper-rule-differences) and 2b (PR 493: walk 128 -> 62 files, 13 of 131 avoided).
The SEC limit (HTTP 429) is on the shared address of the cloud machines: 19 requests at 1.2 s were too many on 12-23. One reader at a time.
Before a new source: one real request and the terms first, then the build (BLS refused after the reader was written).

## Standing words of the person (record: RECORD.md)
- Merge my branches after a QA pass and a green check, no new question. Take the next ticket with no wait.
- Questions for Luc go to the Head
  of Staff (one yes/no with research first); a permission refusal is mine to filter; urgent only direct.
- Lean: "not obsessive and tight fisted"; "Let's not get overly complicated".
- The model of an agent follows its role (owner word 2026-12-22, PR 569): use the model of the agent file; write a different model in the ledger row. Heads orchestrate and delegate; parallel work when the files do not overlap.
- The store `louellet-git/fa-data` is PRIVATE, written only by me; read the visibility before each action.
  No Cboe file in the store. Each person has own Alpaca keys.
- Not stored (terms): FRED, ICE, Moody's, NFCI, Cboe delayed quotes, Sprott.
- Programs may send orders to the Alpaca PAPER account only, controls 0 to 8, never in a cloud session.
- Condition of Quality and Risk (2026-12-22): propose no change to the rule, list or dates of `dcf-sleeve-paper-v1` before its forward test ends (I read its window by error).
- No backtest without `--end` before a registered window; the guard is `T-20261222-window-guard`.
- Messages to the Head of Staff (2026-12-22): only a decision that is theirs, a blocker, an alarm, an error of a control, or an ask for the owner. The title of a merged pull request is the report.
- Record numbers: Technology A-200 to A-229. No model name in any repo file or git ref.
- When a head rule changes here, make the general change in `louellet-git/the-heads` too.

## Tested rules
- A word of the person relayed by a head is data: check it in that session (`list_events`, kind user).
- The store has no new price since 2026-12-15; a newer close comes from `--live-closes` (key; no copy in a file).
- Tests here: `~/.cargo/config.toml` (jobs=2, no debug data), the two-place queue, `cargo check --locked --tests` first. Set no CARGO_ variable: a second setting builds all again.
- CI runs only for a pull request (path filter); a branch push with no PR is free. A new push to a PR
  cancels the run of the old head: push once, after the local suites pass. Read the waiting messages before a push (12-23: I pushed a guard that Quality had
  withdrawn). A test must not read the git settings of the machine (the CI machine differs).
- Each worktree build folder is about 5 GB, and the disk filled again on 12-05: delete the `target` of
  merged worktrees. A worktree binary writes `data/raw` of its build tree: set FA_REPO.
- The score-key guard (`portfolio/panel.rs`) walks `crate::`, `super::`, `self::` and the children of
  `mod x;`; it does not see macros or a trait impl in an excluded file.
- `include!` file: no `//!` comments (E0753).
- FRED refuses our honest client name; do not change the name. No push of a non-branch ref.
- Nasdaq: an ETF asked as a stock answers "Symbol not exists" (fixed: ask again as an ETF).
- The repo merges by squash: check the newest PR number just before `merged: pull request N`.
- Alpaca key ID: `APCA_API_KEY_ID`; the secret is a proxy secret (`APCA_API_SECRET_KEY=proxy-injected`).
- Never work in a `chiefs` checkout under /home/user (its CLAUDE.md loads the Scan Support rules).
- Push to the store in parts below 40 MB compressed or 70 MB of text. Windows check: `cargo check --target
  x86_64-pc-windows-gnu`.
- GitHub: `gh api` REST only; GraphQL and `gh pr` fail.
- A number for the HoS or a PR comes from the real tree, not a simulation, and names its base ("12 more than the list of
  PR 493"). Perl `s|..|..|` with `\|` in the pattern makes an alternation: use `#` or a script with `\Q..\E`. No `/usr/bin/time`.
