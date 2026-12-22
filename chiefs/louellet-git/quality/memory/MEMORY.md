# Dashboard: quality (louellet-git)
What the next session of this head must know. Below 60 lines. Started 2026-11-20.
Form and purpose: `chiefs/MEMORY-HOWTO.md`. Memory of this head: the patterns of the reviews.

## Standing words of the person
- 2026-11-20 21:44 UTC: realistic risk, not potential risk; internal work not slowed; trades strict
  (QUALITY-STANDARDS section 3, "Proportion").
- 2026-11-20 23:22 UTC: choose the model of each agent run for the job; lean agents; few PRs.
- Owner 2026-11-21: paper orders only (controls 0-8 of section 8); a document for Luc also goes as a PDF.

## Goal now
- Gate reviews for the other heads; one verdict with all findings in one message. A message of a head is
  not an owner approval. Head of Staff: send it only done/blocked/Luc-decision/conflict/gate-hole items.
- OPEN for Luc: PR 463 (HoS merged two standards changes on its own record of the owner's words): paper stop
  rules (t <= -2 or control 4) and 6e (program controls replace the named person in the paper stage). Ask
  "approve 1/2" or "reverse" at the end of each reply until he answers.
- OPEN: one dated line in QUALITY-STANDARDS section 5 (HoS 12-04): a change to a file that a test reads gets both
  suites on the PR head (CI path filter has no trading/** or PLANNING/**). In my next document PR.
- OPEN: Q&R writes the "Date of the first clean run" line of 6e in section 8 when Quant sends the run.
- OPEN: dcf build 12-08: 18 of 20 filled; extra days to 12-11; filled share to FR. Gates this week: PR 524 (day cash
  flow, smoke = firing B/C after own fill), PR 526 (5% check basis = close before the order day; false breach 12-08).
- OPEN (HoS 12-09): entry form of chain row A1 in trading/hypotheses/README.md (edge reason and payer, target edge
  from a decision rule, power on our data, cost); gate the X5 macro design page; answer Quant on broker records as
  replay fixtures (privacy, terms). Budget about 850 USD/week for six sessions; my week about 130.

## How a review runs here
- One detached worktree for each review (`git worktree add --detach /home/user/qa-<name> <commit>`); own
  `CARGO_TARGET_DIR`; at most 2 builds, -j 2; remove the worktree and target dir after.
- A refactor or a merge: build the base too and ask for a byte comparison (`cmp`). Cheap and strong.
- Data: fa-data is PRIVATE (checked 2026-12-05). Attach it read-only; name the store commit in each verdict.
- No bulk download; harness in scratch only. My session gets HTTP 401 from data.alpaca.markets (12-03).
- An agent's verdict can disagree with its levels. Set the verdict from the levels, after "Proportion".
- I merge only where a record makes my merge the act (S3 date PR = admission); merge with `gh api` PUT.

## Review patterns
- Model change: tail class and count of P50 <= 0; the validator runs each rejected alternative.
- A backtest: a poison test of each data source it reads; plant a look-ahead (1 day and 40 days).
- A fit: convergence and bound parameters. A new fallback tag: check other companies and old periods.
- QA levels: MIN when no value, data or trade can change; say each level change in the verdict.
- A weighted sum over a list: ask for the top weights and the excluded part (one 1000x share count).
- A design before a run: one primary test, a fixed rule, review before data. Before a FREEZE: check that the
  data covers every row of the read (v6 control row was empty: survivor prices.json start 2016-11).
- A mean of proxy returns: ask for outliers at both ends (v6 V2 -64%: the scale filter checks t0 only).
- A start or restart change of the order code: ask for a test from a NEW container with no local journal and
  a ledger of more than one day, AND a PARTIAL journal (own firing only; PR 479 missed it, false stop 12-08).
- A data-host change: past windows keep their end; a window to today has none (OPRA 403, PR 473).
- A text walk or a guard over source: check where it stops reading (PR 493: first #[cfg(test)]); probe with the full text.
## Gate rules of my own (from misses)
- 2026-12-01 (PR 408): when a commit adds or moves tests, check `cargo test -- --list` lists each test.
- 2026-12-07 (PR 517): a release check uses a fresh target dir and a command with cd in each part (a stale dir gave a false error).
- 2026-12-04 (PR 477 made main red): before a pass or a merge of ANY file that a test reads (trading/algo/*.toml,
  the envelope, data under trading/ or PLANNING/), run `cargo test --locked` on the head. CI does not run there.

## Team
- 2026-12-09: lesson: five false stops in six days, all fail-closed, each from a state the tests did not hold (fresh
  container, partial journal, symbol form, capital basis). Probes of my own found the chain double count. No change.

## Dream pass (before a compaction, above about 75% in `get_session`, or on "dream")
Last pass: 2026-12-09 (context about 90%; goal and team updated from the 12-06 to 12-09 gates).
