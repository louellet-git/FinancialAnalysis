---
id: T-20261222-class-share-order
title: The targets run maps a class share (BF-B) in its orders and positions, or refuses it before the order day
area: trading
status: done
owner: louellet-git
head: quant
story: E4.S5
branch: claude/quant-targets-batch
order: 1
merged: pull request 679
created: 2026-12-22
requested_by: louellet-git
acceptance: A targets file with a name such as BF-B either gives an order in the Alpaca form (BF.B), with the reply, the position and the ledger kept under the store name, or the asset check refuses the file with a clear text. A test with the fake broker for the chosen way. Done before the next targets file (March 2027).
---
Found in the work on `T-20261208-alpaca-symbol-edge`: the reads now use the Alpaca form, but the order still sends the name of the targets file, and the
positions and orders of the broker would come back as BF.B. No name of the file of 2026-12-08 is a class share, so no order was affected.

Chosen way (2026-12-22): refuse. The asset check puts a class share in the exclude list with no read of the broker, and a targets file that holds one is refused at the run.
A map in the order, the reply, the position and the ledger is more order code for one name of the S&P 500 list that can come up (BF-B). The benchmark list keeps the name.
The reason text of an exclusion said "one share above 5%" for each case. It now names all cases of the asset check. No file on main uses the old text.
