---
id: T-20261222-own-sleeve-gross
title: The gross exposure check of a sleeve counts only its own positions
area: trading
status: in-progress
owner: louellet-git
head: quant
story: E4.S7
order: 2
branch: claude/quant-own-sleeve-gross
created: 2026-12-22
requested_by: louellet-git
acceptance: The gross check of an entry compares the positions of the sleeve itself (from its ledger) plus the order with 100% of the sleeve capital. A check of the whole account against the account limit stays. With the numbers of 2026-12-16 (17,467.50 USD of dcf-stocks, a spy-a capital of 14,768 USD, a buy of 689.56 USD) the buy passes; a test shows one own position that makes the check refuse. Quality and Risk pass the gate.
---
Found on 2026-12-16: spy-a firings A and B had each buy refused, "gross exposure 17467.50 USD plus 689.56 USD is over 100% of the capital", because the
check adds the positions of dcf-stocks and compares them with the capital of spy-a. Item 2 of the Head of Staff order of 2026-12-22, before two
sleeves share the account again.
