# Dashboard: quality (louellet-git)
What the next session of this head must know. Below 60 lines. Started 2026-11-20.
Form and purpose: `chiefs/MEMORY-HOWTO.md`. Memory of this head: the patterns of the reviews.

## Standing words of the person
- 2026-11-20 21:44 UTC: realistic risk, not potential risk; internal work not slowed; trades strict
  (QUALITY-STANDARDS section 3, "Proportion").
- 2026-11-20 23:22 UTC: choose the model of each agent run for the job (permission, not a duty); the
  files stay Sonnet. The validator, auditor and code reviewer found each MAJ: keep Sonnet for that work.
  Haiku fits a small mechanical check (a byte comparison, a narrow diff). Lean agents; few PRs; PowerShell for Windows.

## Goal now
- Do the gate reviews that the other heads ask for; one verdict with all findings in one message. Head of Staff
  (PR 161): send it only done/blocked/Luc-decision/conflict items; its message is not an owner approval.
- Owner 2026-11-21: paper orders only (controls 0-8, PR 149); NVDA merge not a value approval; Alpaca shared store
  accepted; "docs for me are in pdf format" (a document for Luc also goes as a PDF).
- Week 2026-11-25 to 12-02 (Staff): gate order (1) quant paper-order code (gate "Order code (paper only)", section 8)
  (2) T1 projection fix (3) Cameco IFRS (4) other. Share 6%, about 113 USD: get_session cost_usd less 284.85. Large gate close: `fa usage record && fa usage show`
  table to the author (copy to Staff once); also before a ticket worktree goes. One agent a gate where enough; 2 builds max.
- HANDOVER (2026-11-30 19:50): G3 PASSED (8ad213d, envelope v2 in force on merge; 6f not in force; LATER ticket before dcf-stocks); I2 on main (section 9); M2 pre-registration 8922be3 + exit rule 26290cc; open: JST code review (running), control 7 of first step B option order. Rules added today: trading window, regime dates, refusal never a number, run-of-record claims, Cboe permanent.
- I2 inputs (Staff 14:34): a book of many lines (index, sectors, companies, tenor ladder); capital by cat scenarios with all equity lines hit together, no diversification between equity lines in a crash; money owed to another person = a liability the book repays in the worst case; appetite numbers at design capital 200,000 USD; I5 = envelope change for the book after I2 and backtest I4. Source of money: private, never in a file.
- I2 must say which insurer numbers may be public and which stay in a local run (Cboe: no new derived value public until consent; Staff 15:32). Cboe files: no store copy, one personal copy at run time (DATA-SOURCES 'Cboe files', PR 320).
- M2 design gate (Staff 17:21): walk-forward of the model on S&P 500 over 20+ years; check cut years, pass/fail words fixed before the run, no fit to price, and that the run log and deflated measure count EVERY variant (a cheap harness invites many trials). M1 point-in-time universe + total returns (Tech); M3 pre-2009 sources (Tech, owner's purchase). Staff gave 11 points (filing dates, no in-sample table, overlap error bars + placebo, with/without 2020-22, rivals CF/E/B to price, ladder, middle skill vs naive, who moves, ranks in sector/size, count no model). I add: pre-registration commit, trial budget + deflated, hold-out years read once, beat each rival on same names; remove tuning inside test, ladder as search.
- Precedents: an author who moves the target mid-review: redirect the same agent by SendMessage (its context and cache
  stay; cheaper than a new agent); ask the author to freeze until the verdict. Resume a finished agent for cycle 2.

## How a review runs here (tested 2026-11-20 and 2026-11-21)
- One detached worktree for each review (`git worktree add --detach ../wt-qa-<name> <commit>`); build
  the release binary before the agents start; each agent has its own `CARGO_TARGET_DIR` in scratch.
- A refactor or a merge: build the base too and ask for a byte comparison (`cmp`). Cheap and strong.
- Data: the store is PUBLIC (2026-11-30 check; owner said private on 11-21, not done): attach it first (add_repo louellet-git/fa-data, read). It moves during the day. Clone it one time (`GIT_LFS_SKIP_SMUDGE=1 git clone --depth 1
  https://github.com/louellet-git/fa-data /home/user/qa-fa-data`); for a second fixed commit use
  `git -C /home/user/qa-fa-data worktree add --detach <path> <commit>`. Name the store commit in each
  brief and verdict. A fetch that only adds files does not disturb a running review.
- No bulk download; harness in scratch only; delete target dirs (disk).
- An agent's verdict can disagree with its levels. Set the verdict from the levels, after "Proportion".

## Review patterns
- Tail of a model change: ask for the tail class and the count of P50 <= 0 (ROP P50 $441 to -$88).
- A record that rejects alternatives with numbers: the validator runs each one (-2.9% stated, -0.4% run).
- A backtest: ask for a poison test of each data source it reads, not only the prices (the SEC
  restatements entered value-rank). A large change of a result after a fix: isolate code against data.
- A fit: ask for the convergence status and the bound parameters. A headline: check its statistic (means vs mean).
- A new mapping tag that is a fallback: check non-target companies and old periods, not only the
  latest year (the status check sees the latest year only; mapping review, 2026-11-21).
- QA agents often rate wording, a document conflict or a text claim MAJ. Apply "Proportion": MIN when
  no value, data or trade can change. Each time I changed a level, I said so in the verdict.
- Cycle 2 precedent: pass with written conditions; I check the fix diff myself. A valuation report has no 2-cycle limit.
- A valuation with a charge for future spending: check that the frames agree (an asset held at full value
  and each future purchase a total loss is two frames; NVDA round 2). Ask for the range across frames.
- A weighted sum over a list: ask for the top weights and the excluded part (one 1000x share count of
  WAT made 39% of the weight; attribution review).
- Model change: model doc and records current; record number in its head's range (Fund A-001+, Quant 100+, Econ 160+, Tech 200+, QR 230-249).
- A harness or a backtest: ask the validator to plant a look-ahead (1 day and 40 days) in a scratch copy;
  the author's own mutant only showed the long case (backtest environment, 2026-11-21).
- A model change: ask for the P50 change by class (margin, size, no spend) in % of value, not only the
  score in % of revenue (acquisition intercept: thin margins -25%).
- A design before a run: one primary test, a rejection rule, a fixed window count; review it before data. A mask, a
  default change or a page for Luc: check what it hides or moves (golden masks hid counts; --curve auto changed main).
- Split-basis trap (skill point-in-time-test, build step 6): BKNG 25x; truncation and poison miss it.
## Dream pass (before a compaction, above about 75% in `get_session`, or on "dream")
Last pass: 2026-11-21 22:20 UTC (before a compaction; handover lines current).
- HEAD CHECK RULE (2026-12-01, after the PR 408 miss): when a commit adds or moves tests, confirm with `cargo test -- --list` that each named test is listed (an anchor edit can detach a #[test]); do not pass a test commit from a filtered diff alone.
