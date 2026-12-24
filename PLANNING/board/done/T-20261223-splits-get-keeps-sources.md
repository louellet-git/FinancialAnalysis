---
id: T-20261223-splits-get-keeps-sources
title: A new run of `fa splits get` keeps the SEC sources of the split rows
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 6
story: E5.S2
branch:
created: 2026-12-23
acceptance: "A run of `fa splits get` keeps the source text of a row that cites an SEC filing, when the ticker, the ex date and the ratio are the same; a test with a fixed file shows it; a row with a different ratio gives a message and is not changed in silence."
---
Found in `T-20261222-split-rows-source`. The command writes the whole file `_corporate/splits.csv` again, so the 15 source texts that a person read
from SEC filings would go back to "no SEC fact". Until this ticket is done: do not run `fa splits get` on the store.

Wait for the branches of Quant: `market/splits.rs` and `market/splits_cli.rs` are not free (their answer of 2026-12-23).

2026-12-24: done (`splits::keep_stored`). A stored row that cites a filing stays with its source, date and ratio; a run that gives a different date or ratio, or no split, prints it.
A second fault, found here: a run for one ticker wrote a table with that ticker only; now the rows of the other tickers stay. Check on the real table of the store (no request): the old
sources of 2026-12-22 as the "run" and the table of today as the "stored" one give the table of today, with all 15 cited rows.
