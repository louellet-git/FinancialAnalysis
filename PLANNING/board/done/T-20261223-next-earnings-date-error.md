---
id: T-20261223-next-earnings-date-error
title: "How wrong is the next earnings date that we calculate from the SEC 8-K dates?"
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1.6
story: E5.S2
branch: claude/earnings-date-error
created: 2026-12-23
merged: pull request 640
acceptance: "One command measures, walk-forward on the store, the error of `estimate_next` at 60, 30, 14 and 7 days before each past report: median and 90th percentile, the share with no result, and the share where the real date is earlier than the estimate; it compares three methods (chosen on the years before 2024, reported on 2024 and later); each command that asks \"is there a report before the option expires\" can use the 90% range."
---
Why: Nasdaq refuses our client, so the store gets no new earnings date. An option trade needs to know if a report comes before the expiry. The method and the cleaning rules:
`docs/research/estimates-source-2026-12-23.md`, "Next earnings date without a source".
