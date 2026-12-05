---
id: T-20261201-s3b-additions
title: Add the factor exposure and the name concentration to the backtest report of the DCF sleeve (a description)
area: trading
status: done
merged: PR 407 (the pull request that closed the ticket on the board)
owner: louellet-git
requested_by: louellet-git
head: fundamental
story: S3b
order: 0.026
branch: claude/s3b-additions
created: 2026-12-01
acceptance: `fa portfolio backtest --strategy dcf-sleeve --factors DIR` prints the regression of the monthly excess on the six French factors (Newey-West; the intercept with its t, the loadings, the share of the variance, the months) and the contributions of the 5 largest names and the 2026 row by name; the report has a new section with both; the validation of Quality and Risk passed.
---
Asked by the Head of Staff on 2026-12-01 after reading the S3b report: how much of the excess of +8.27% a year is a factor
tilt (value, size) that an index fund gives at a lower cost, and how much of it comes from a few names. A description of
the rule on survivors, no change to the rule, no new variant. The French files are used under the decision of Quality
and Risk (the store copy; only aggregates with the citation; never a monthly series of the factors or of the sleeve).

**Merged:** PR 401 (b977aa3), 2026-12-01, after the gate of Quality and Risk (PASS-WITH-NOTES on 6d5fedf; the fixes MIN-1
to MIN-5 in 52eb891, PASS). Result (a description, in sample, on survivors): after the six factors an intercept of +0.66%
a month remains (t 3.10 with 12 lags, 2.95 with 4); size +0.35 and momentum -0.31 are the large loadings; the 5 largest
of 112 names give 38% of the arithmetic sum of the contributions (before the cost of the sleeve). The report also states
that the backtest engine is the engine of main, not of v1 (the utilities). The page of record stays on store 48f0b33.
