---
id: T-20261130-scorecard-sleeve-history
title: The scorecard reads the whole sleeve history; stops on the sleeve's own value
area: trading
status: done
merged: PR 417
owner: louellet-git
head: quant
story: E4.S5
order: 2
branch: claude/quant-s3-sleeve
created: 2026-11-30
requested_by: louellet-git
acceptance: Before 2027-01-30 (G3 gate, item LATER). The scorecard and `fa algo report` read the whole history of each sleeve (not 60 or 100 days of orders and a few months of equity); the start capital never falls back to the equity of today; the false "no order of ours" breach after the look-back is gone; the benchmark drawdown is reported for the 1.5x test. The sleeve stop and the daily-loss line use the sleeve's own value (capital + the cash flows of our fills + the mark of its positions), and then admit() can admit a dcf-stocks task (it refuses one until then).
---
From the G3 gate of Quality and Risk (2026-11-30). Until this ticket is done, spy-a and spy-opt-b use the account
equity for the sleeve stop and the daily-loss line (accepted for now because their size bounds the loss far below
either stop), and dcf-stocks may not start.
