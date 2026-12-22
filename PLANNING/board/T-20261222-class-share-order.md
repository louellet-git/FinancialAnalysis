---
id: T-20261222-class-share-order
title: The targets run maps a class share (BF-B) in its orders and positions, or refuses it before the order day
area: trading
status: backlog
owner: louellet-git
head: quant
story: E4.S5
order: 1
created: 2026-12-22
requested_by: louellet-git
acceptance: A targets file with a name such as BF-B either gives an order in the Alpaca form (BF.B), with the reply, the position and the ledger kept under the store name, or the asset check refuses the file with a clear text. A test with the fake broker for the chosen way. Done before the next targets file (March 2027).
---
Found in the work on `T-20261208-alpaca-symbol-edge`: the reads now use the Alpaca form, but the order still sends the name of the targets file, and the
positions and orders of the broker would come back as BF.B. No name of the file of 2026-12-08 is a class share, so no order was affected.
