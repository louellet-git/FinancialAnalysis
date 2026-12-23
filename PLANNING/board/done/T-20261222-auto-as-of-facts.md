---
id: T-20261222-auto-as-of-facts
title: "fa dcf auto --as-of and screen --as-of use facts that were filed after the date"
area: engine
status: done
merged: pull request 654
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
story: E5.S1
branch: claude/as-of-facts
created: 2026-12-22
acceptance: "With a past `--as-of`, `fa dcf auto` and `fa dcf screen` use only the facts that were filed on or before the date (as `fa dcf implied --as-of` does), or they refuse; without `--as-of` each output is byte-identical; a test with a later filing shows it."
---
Found on 2026-12-22 (`docs/traps/2026-12-22-share-classes-give-no-share-count.md`). The help text says "date of the model and of the yield curve", which is true,
but a reader takes the value as one of that date. Example: CRWD with `--as-of 2020-04-17` uses 1,044.5M shares of a filing of 2026.
Not affected: `fa dcf implied`, `fa dcf pit`, `fa portfolio panel` and the paper sleeve cut the facts at the date. Before the change, search the
documents for a number that came from `auto --as-of` or `screen --as-of` with a past date, and tell the Head of Fundamental Research.

## Result, 2026-12-23 (branch claude/as-of-facts)
With `--as-of`, `fa dcf auto` and `fa dcf screen` read only the facts filed on or before the date and the last close on or before it (10 days
at most). One line on stderr names what is not cut: the parameter table, the default rules, the split table (it must agree with the
split-adjusted closes), the SIC codes and the member lists. Without `--as-of` the output is the same (IBM, JNJ, NEE, STT; 30 tickers of `screen`).

Old numbers in documents that a new run changes (for the Head of Fundamental Research):
| Document | Old | On the store 7834827ff |
|---|---|---|
| `docs/assumptions/A-039-equity-weight-fixed-point.md`, lines 71 to 73 (value / refused) | 393/110, 395/108, 420/83 | 356/147, 371/132, 384/119 |
| `analysis/priors/base_four_quarters_result_2026-12-22.md`, line 47 (MU, 10-Q filed 12-18) | P50 228 | 118 |
| `done/T-20261130-dual-class-shares.md`, lines 14 and 27 | CRWD has a value | refused |

The same fault was in `fa dcf utility --as-of` and `fa dcf assumptions --effect --as-of`: corrected with the same functions (2026-12-23). An effect block of a record
that was made with a past `--as-of` can change when it is made again. Not checked: older store commits.
