# Dashboard: technology (louellet-git)
For the next session of this head: how the environment and the sources behave, and what the person
decided. Keep this file below 60 lines. Started 2026-11-20.
Dream pass: 2026-12-09 19:15 UTC (before a compaction). Hook: hook not seen (compactions of 2026-12-09 and 2026-12-22).
Team line (2026-12-09): lesson: I sent the HoS a reach count from a simulation (63, real 62) and a gain with no base
(the HoS read 4, real 12); change: tested rule below (a number of record comes from the real tree, with its base).

## Order now (Head of Staff, 2026-12-23, 00:42 and 01:07 UTC; owner 00:40 UTC: parallelize, refactor, finish tickets)
1. Four agents at the same time until the reset (2026-12-23 16:00 UTC), each in its own worktree, builds through the shared queue.
2. `T-20261223-yahoo-stop` (this change), then `T-20261222-price-source-stop` (branch claude/live-closes), then the weekly premium run where the key is.
3. RF stage 3a (test files), stage 4 with the helper rules; 3b (split of `paper.rs`) after the word of Quant.
4. `T-20261222-session-cost`, `T-20261223-next-earnings-date-error`, the four official series, the four Yahoo replacement tickets, the 15 split rows, `T-20261206-missing-price-files`, D3, D5, D6, M1, M3.
5. Moved: Economics has economics-data, fred-local, e7-monthly-run, premium-series-new-base. Fundamental Research has filing-values, share-fault-follow-up, gone-return-hole, m3-pre2009. I review their code.
6. Protected: the store runs (no price and no estimate since 2026-12-23). The daily option save is off (day 16 of 20; delete nothing).
Done 2026-12-23: PR 611 (window guard, append-only records).
Done 2026-12-22: PRs 571, 575, 576, 583 (B3 part 1), 587 (scale errors).
Done: M6 (v6 blind read, PR 444, TOTAL FAIL); RF stage 1 (PR 488, 8 of 131 key changes avoided); RF stage 2
(PRs 490-492; 4 findings in T-20261206-helper-rule-differences) and 2b (PR 493: walk 128 -> 62 files, 13 of 131 avoided).
Open: the store run check "more than 1% of the SEC companies old" failed on 12-03 (after the reset);
a weekly-mode run before each rebalance build (FR asked; to the board after the reset).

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
- Nasdaq daily prices lag: the close of day D was missing at 23:00 and 01:17 UTC, present at about 12:00
  UTC on D+1. A build that needs the close of D: run the store in the morning of D+1 (weekly mode, about
  75 min to the prices, push at the end, about 2 h 15 min in all).
- CI runs only for a pull request (path filter); a branch push with no PR is free. A new push to a PR
  cancels the run of the old head: push once, after the local suites pass.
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
