---
id: T-20261130-panel-ratios-shuffle
title: Signal panel columns for M2 (FCF, earnings and book value to price) and a shuffle placebo
area: trading
status: done
merged: PR 374
owner: louellet-git
requested_by: louellet-git
head: technology
order: 1
branch: claude/panel-ratios-shuffle
created: 2026-11-30
acceptance: Each panel row has FCF/price, earnings/price and book/price from the same vintage and close as the score (empty when a value is missing, never guessed); `fa portfolio backtest --signal fcf_yield|earnings_yield|book_to_price` ranks on a column; `--shuffle SEED` permutes the scores across tickers on each date; fixed-answer tests; a real run with the panel.
---
Needs (2) and (4)-(5) of the M2 design (Head of Staff, 2026-11-30): rival signals and a placebo, on the panel of B2.
