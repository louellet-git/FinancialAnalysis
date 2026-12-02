---
id: T-20261202-refactor-evidence
title: "RF step 1: the evidence page of a forward-looking refactoring (where the code costs us now; three to five stages by value against cost)"
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
branch: claude/refactor-evidence
created: 2026-12-02
merged: pull request 435
acceptance: "One page with evidence (sizes, co-change, duplicated logic, build and test time, key changes that force a panel rebuild, the files a new sleeve or data set touches) and three to five stages in order of value against cost; each stage with what it changes, what it makes cheaper, its risk and the proof of no change of behaviour. No code change. Quality and Risk gates the page; the Head of Staff decides the start of stage 1."
---
Owner request, 2026-12-02 21:08 UTC: "Please add in a refactoring of the code base to improve from a forward looking perspective."
Chain row RF in PLANNING/board/EPICS.md. Rules: a refactoring pull request changes no number; the engines of record, the frozen
reports and the closed decisions stay; Rust stays the main language; no new layer that has no user today; no change of the CI
workflow. It must not delay the stock sleeve build of 12-04, the version 6 freeze or the gone-return work.
