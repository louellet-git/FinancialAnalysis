---
id: T-20261202-sec-float-proxy
title: "SEC cover price proxy: public float / share count from the 10-K facts, a scale filter with no price, and a check against real prices"
area: data
status: done
merged: PR 428
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/sec-float-proxy
created: 2026-12-02
acceptance: "One Rust command gives, for each company-year with dei:EntityPublicFloat, the proxy price (float / share count, split-adjusted) and a scale flag from the facts alone (no price). A check command compares the proxy with the real store prices for the names with both: level, 1-year and 3-year return, Spearman inside each year, and for the scale filter the errors removed and the good values removed. Fixture tests with fixed answers. Quality and Risk validates the page."
---
Decision of the Head of Staff (2026-12-02): the SEC cover proxy is the main price route for M2 version 6 (the only free
source with the companies that left; no key). A first measurement (a one-time script, survivors 2017-2026) gave a rank
correlation of 0.94 (1 year) and 0.96 (3 years) against real returns over the same float dates, and about 2.3% scale
errors in the SEC float facts. This ticket makes it reproducible in Rust and adds the scale filter.
