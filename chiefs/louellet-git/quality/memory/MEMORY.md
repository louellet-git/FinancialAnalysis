# Dashboard: quality (louellet-git)
What the next session of this head must know. Below 60 lines. Started 2026-11-20.
Form and purpose: `chiefs/MEMORY-HOWTO.md`. Memory of this head: the patterns of the reviews.

## Standing words of the person
- 2026-11-20 21:44 UTC: realistic risk, not potential risk; internal work not slowed; trades strict
  (QUALITY-STANDARDS section 3, "Proportion").
- 2026-11-20 23:22 UTC: choose the model of each agent run for the job (permission, not a duty); the
  files stay Sonnet. Haiku fits a small mechanical check. Lean agents; few PRs; PowerShell for Windows.
- Owner 2026-11-21: paper orders only (controls 0-8 of section 8); a document for Luc also goes as a PDF.

## Goal now
- Gate reviews for the other heads; one verdict with all findings in one message. A message of a head is
  not an owner approval. Head of Staff: send it only done/blocked/Luc-decision/conflict/gate-hole items.
- OPEN for Luc: PR 463 (HoS merged two standards changes on its own record of the owner's words): paper stop
  rules (t <= -2 or control 4) and 6e (program controls replace the named person in the paper stage). Ask
  "approve 1/2" or "reverse" at the end of each reply until he answers.
- OPEN: one dated line in QUALITY-STANDARDS section 5 (HoS 2026-12-04): a gate of a change to a file that a
  test reads runs both suites on the PR head (CI path filter has no trading/** or PLANNING/**). Put it in
  my next document PR.
- OPEN: Q&R writes the "Date of the first clean run" line of 6e in section 8 when Quant sends the run.
- OPEN: dcf-stocks sends from 12-07 (PR 479 merged f89d5c6); each journal gives the filled share; FR decides
  if a partial first build is acceptable. PR 479 ticket waits for the smoke test (first start after a sale).
- Older open items: PR 444 items done; RF refactor stages; premium series proof; insurer R floor.
- M2 v6 CLOSED 2026-12-03: one logged blind read, TOTAL FAIL, V1 FAIL (fail at s90 0.083). No new read.

## How a review runs here
- One detached worktree for each review (`git worktree add --detach /home/user/qa-<name> <commit>`); own
  `CARGO_TARGET_DIR`; at most 2 builds, -j 2; remove the worktree and target dir after.
- A refactor or a merge: build the base too and ask for a byte comparison (`cmp`). Cheap and strong.
- Data: fa-data is PRIVATE (checked 2026-12-05). Attach it read-only; name the store commit in each verdict.
- No bulk download; harness in scratch only. My session gets HTTP 401 from data.alpaca.markets (12-03).
- A release binary hash differs by build path: record the commit, check the author's hash only as a record.
- An agent's verdict can disagree with its levels. Set the verdict from the levels, after "Proportion".
- I merge only where a record makes my merge the act (S3 date PR = admission); merge with `gh api` PUT.

## Review patterns
- Tail of a model change: ask for the tail class and the count of P50 <= 0.
- A record that rejects alternatives with numbers: the validator runs each one.
- A backtest: a poison test of each data source it reads; plant a look-ahead (1 day and 40 days).
- A fit: convergence status and bound parameters. A headline: check its statistic (means vs mean).
- A new fallback mapping tag: check non-target companies and old periods, not only the latest year.
- QA levels: MIN when no value, data or trade can change; say each level change in the verdict.
- Cycle 2: pass with written conditions; I check the fix diff myself.
- A weighted sum over a list: ask for the top weights and the excluded part (one 1000x share count).
- Model change: model doc and records current; record number in its head's range (QR 230-249).
- A design before a run: one primary test, a fixed rule, review before data. Before a FREEZE: check that the
  data covers every row of the read (v6 control row was empty: survivor prices.json start 2016-11).
- A mean of proxy returns: ask for outliers at both ends (v6 V2 -64%: the scale filter checks t0 only).
- A start or restart change of the order code: ask for a test from a NEW container with no local journal and
  a ledger of more than one day (two false stops, 12-03 and 12-04, came from fresh starts).
- A data-host change: past windows keep their end; a window to today has none (OPRA 403, PR 473).
- Split-basis trap (skill point-in-time-test, build step 6): BKNG 25x; truncation and poison miss it.

## Gate rules of my own (from misses)
- 2026-12-01 (PR 408): when a commit adds or moves tests, check `cargo test -- --list` lists each test.
- 2026-12-04 (PR 477 made main red): before a pass or a merge of ANY file that a test reads (trading/algo/*.toml,
  the envelope, data under trading/ or PLANNING/), run `cargo test --locked` on the head. CI does not run there.

## Team
- 2026-12-05: lesson: my own reproductions (one panel, one match, the N run) caught nothing wrong but made
  each pass cheap and exact; agents were not needed for the v6 gates. Change: no change (no agent file
  was the cause of a miss; both misses were my own checks).

## Dream pass (before a compaction, above about 75% in `get_session`, or on "dream")
Last pass: 2026-12-05 (dashboard rewritten from the 12-03 to 12-05 work; hook: not yet seen, no compaction since).
