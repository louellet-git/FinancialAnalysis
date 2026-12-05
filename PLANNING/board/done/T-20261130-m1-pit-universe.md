---
id: T-20261130-m1-pit-universe
title: M1: test universe = the S&P 500 on each date, with removed members and total returns
area: data
status: done
merged: PR 377
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/m1-pit-universe
created: 2026-11-30
acceptance: The backtest universe is the S&P 500 members on each date (fja05680 list, from 2004-04-02), with the removed members (SEC facts by CIK, prices of delisted names where a source has them) and total returns with dividends; the counts of removed members with and without data are written.
---
Chain row from the Head of Staff, 2026-11-30, after a word of Luc (about 17:20 UTC): "Where are we with our market model and
seeing how it performs by backtesting? Not just for stocks we're interested in but for all, we need an efficient low token
cost way to do so/calibrate and test. For S&P500 stocks across time. We need more than only 20 years of data."
