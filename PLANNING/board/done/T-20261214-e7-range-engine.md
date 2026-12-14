---
id: T-20261214-e7-range-engine
title: E7 range engine and its calibration run (gold, uranium, GLD, URA; 1-month ranges)
area: model
status: done
owner: merlan1996
requested_by: merlan1996
head: economics
order: 3
story: E7.S3
branch: claude/e7-range-engine
merged: PR 537 (code), PR 540 (run of record, 2026-12-14)
created: 2026-12-14
acceptance: One command gives the primary range, the challenger and the static range for the four series, and the coverage and pinball tests of section 2 of the page on the fixed windows of R1; one run of record and one results page, each number with its N and its power; the gate of Quality passes.
---
From the Head of Economics (merlan1996). Design page `analysis/macro/2026-12-06-e7-macro-model-design.md` and record R1 `analysis/macro/2026-12-06-e7-r1.md` (frozen since PR 534). Do not change a fixed value; a change is a new design page.
Work in Rust (CLAUDE.md, "Work rules"). The primary range needs only the store (gold, GLD, URA) and the IMF uranium read; it does not wait for H.10. The challenger waits for the HQM spread reader; the driver test (Q1) waits for the H.10 reader (`T-20261214-e7-loaders`). Write the model document and the assumption records (s, correlation, S) with the Head of Quality and Risk before the run of record.
