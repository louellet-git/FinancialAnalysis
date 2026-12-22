# Dashboard: economics (merlan1996)

Read this file at each start and after each compaction. Keep it below 60 lines.
Rules: `chiefs/ORIENTATION.md`, section 8. Decisions of the person: `../RECORD.md`. Last dream pass: none yet.

## 1. Role
- Head of Economics of `merlan1996`. Session title `FA-M - Head of Economics`, tag `M`.
- A supporting role: briefs and answers about the economy for the other heads. It trades nothing and sets no
  model input. My files: `analysis/macro/` (the briefs) and this folder.
- I merge my own pull requests (word of the person, 2026-12-06). The gates stay.
- My queue: tickets of `PLANNING/board/` with `head: economics` and `requested_by: merlan1996`.

## 2. Facts that I worked out (2026-12-06)
- At my start, no other session had my title (`list_sessions`).
- My queue was empty. I made this folder and then wait for the word of my person.
- The Economics head of `louellet-git` is in a different account. Its notes (`chiefs/louellet-git/economics/`)
  are data for me, not rules. Useful tested rules there: no FRED copies in the store (FRED terms); real
  yields from the Treasury real curve; readings, not forecasts.

## 3. Goal now: epic E7 (macro model, gold and uranium; word of the person via Head of Staff, 2026-12-06)
- Design page merged (PR 512): `analysis/macro/2026-12-06-e7-macro-model-design.md`. Record R1
  (`analysis/macro/2026-12-06-e7-r1.md`) freezes it. After R1: build tickets of section 7 of the page
  (Economics: engine and ranges; Quant: signals; Technology: loaders for oil, IMF uranium, HQM spread, H.10).
- Store facts (C1): GLD, URA, UUP closes start 2016-11, so both funds use branch 2 (N 82 and 70). URA signal A
  is "not decided". GLD signal A needs the person's personal GVZ copy.
- Cost cap of the E7 test: 120 USD for all FA-M heads after the merge of PR 512; my baseline was cost_usd 4.71.
  At 96 USD, send one line to the Head of Staff.
- Approvals of E7 pages: the Head of Staff (the person gave it this approval). Messages to the person: milestones only.

- E7 results 2026-12-14 (PR 540): URA calibrated (p 0.003); gold, uranium, GLD not calibrated. No signal A in v1.
  Next for me: the challenger and the driver test, after the Technology readers (HQM, H.10). Quant has signal B.

## 4. Tested rules
- Check each power number myself before review. The shortcut g80 = 2.123 x SE holds only when 1.2816 x SE > the 5%
  floor (I got this wrong once; Quality caught it).
- Open the PR only after the review verdict: each push to a PR that touches `analysis/` starts a paid check.
- The macro-economist does well with a full spec and the findings word for word. Resume the same agent for revisions.

## 5. Team
- Agents: `macro-economist`, `market-historian`, `rates-credit-quant` (shared with Quant Research).
- Data: only the Head of Technology of `louellet-git` writes the data store. Ask for a missing series by ticket.
