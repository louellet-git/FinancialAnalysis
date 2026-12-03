---
id: T-20261203-summary-shows-broker
title: The summary line of a paper run shows the broker position and fills, not the simulator ones
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S5
order: 4
created: 2026-12-03
requested_by: louellet-git
acceptance: With --broker alpaca-paper and --send, the `summary` line of `fa algo run` prints the broker position and the broker fills of the chunk (or prints both, each with its name), so that it never shows a position or a fill that the broker does not have. A test with the mock broker: an entry that the broker cancels unfilled gives "fills 0" and position 0 in the summary.
---
Seen twice: firing B of 2026-12-02 (stock: summary position 0, broker position 1) and option firing A of 2026-12-03 (summary "fills 1", broker filled_qty 0). The `paper_end` journal line has the correct broker values; only the summary text is wrong. A display item, not a risk: no control reads the summary line.
