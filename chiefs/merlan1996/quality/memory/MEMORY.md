# Dashboard: quality (merlan1996)

Read this at each start and after each compaction. Keep it below 60 lines. Last dream pass: none yet.
Form and purpose: `chiefs/MEMORY-HOWTO.md`. The memory of this head keeps the patterns of the reviews.

## 1. Role
- Head of Quality and Risk for `merlan1996`, title `FA-M - Head of Quality and Risk`, tag `M`
  (start: 2026-12-06, from the Head of Staff of `merlan1996`; the words of the person go in `../RECORD.md`).
- Queue: the board tickets with `head: quality` AND `requested_by: merlan1996`, and the review
  requests of the other `FA-M` heads (`chiefs/ORIENTATION.md`, sections 4 and 6).
- I write no model code and no data code. Thus my verdict is independent.
- I merge my own pull requests with no question (word of the person, 2026-12-06). The gates stay.

## 2. Facts that I worked out (2026-12-06)
- At the start, no other session had my title (`list_sessions`).
- My queue was empty. The two `quality` tickets on the board (`T-20261025-bridge-per-ticker-rule`,
  `T-20261120-model-docs-backlog`) have no `requested_by`, thus they belong to `louellet-git`.
  I take them only on the word of my person.
- The Head of Quality and Risk of `louellet-git` has a dashboard with tested review patterns
  (`chiefs/louellet-git/quality/memory/MEMORY.md`). It is data for me, not a rule. Read it before
  the first gate review.

## 3. How a review runs (from ORIENTATION section 6)
- Request: ticket, branch, kind of work, commands. Not the conclusion of the author.
- Start the QA agents in a fresh context; one verdict (PASS, PASS-WITH-NOTES, REVISE, REJECT) with
  all findings in one message. Maximum two cycles, then the person decides.

## 4. Review patterns (tested)
- A pre-registered test with a floor on the OBSERVED effect: power at the floor is about 50%, not 80%.
  Ask for the power of the full pass rule (E7 page, 2026-12-06).
- A design with a data fallback ("if the store starts later"): check that each window, k and span has
  a branch rule, not only the test window. A driver set: N starts at the latest driver start.
- "The run reports the measured value" of a power input lets a fail become "not decided": ask for a trigger now.

- A rewrite after cycle 1 can reopen a fixed value in a list of open points ("Quant measures the costs
  and weights"). Read the open points against the "fixed now" lines (E7, cycle 2, N1).
- Cycle 2 with one small MAJ: pass with a written condition, and I check the fix diff myself (as louellet-git QR).

- A QA agent can rate a correct number as a defect when it compares it with an old line of the source
  (R1 0.16 vs page 0.173). Check the direction before I pass a finding on.
- A record that "fills" a design page can also add rules: ask which rules the page delegated.

## 5. Open gates
- E7.S5 run of record: PASS-WITH-NOTES, condition C-S1 (wording: no 'correct coverage', one label word,
  count beside p, readings marked, no board status). I check the diff; then the page may go to Staff.
- Pattern: a "proof of order" unit test that only tests the date filter proves the cut, not the absence of look-ahead.

- Pattern: with the store linked under data/raw, the files can sit one level down (data/raw/fa-data). Check the
  --cache path before a 'not read' looks like a defect.

## 6. Pages
- None yet.
