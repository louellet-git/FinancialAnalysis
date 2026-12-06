---
id: T-20261206-score-walk-cfg-test
title: "The score-key guard walk reads the code after a test-only item"
area: engine
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: technology
order: 6
story: E6.S6
branch: claude/score-walk-cfg-test
created: 2026-12-06
acceptance: "`reached()` in rust/src/portfolio/panel.rs stops reading a file only at a `#[cfg(test)]` that a `mod` item or a `#[path]` line follows (or the guard test fails when a reached file has a `#[cfg(test)]` on an item that is not a module). A mutant test: production code after an early `#[cfg(test)] fn` that names a listed module must be reached. The guard test passes on main with the same exclude list. Do this before the next change of rust/score_key_exclude.txt."
---
Finding 1 of the QA gate of PR 493 (RF stage 2b, 2026-12-06). Today `reached()` reads a file up to its first `#[cfg(test)]`
(`full.split("#[cfg(test)]").next()`). No reached file has a `#[cfg(test)]` on an item that is not a module (QA checked each file
of the full-text walk), so the exclude list is correct today. Such items exist in files that the walk does not reach now
(dcf/market_jst_score.rs, walkforward.rs, wf_v6.rs, wf_power.rs, trading/algo/paper.rs). If an edit makes one of them reached, a
call from the code after that item to a listed module is not seen: the key does not change for a changed score code, and an old
panel is accepted.
After this ticket: a separate pull request may list the 37 other files that the walk does not reach (17 of 131 key changes
avoided in all, against 13 now), with the same proof as stage 2b and a full-text walk run (QA gates it).
