---
id: T-20261222-auto-as-of-facts
title: "fa dcf auto --as-of and screen --as-of use facts that were filed after the date"
area: engine
status: in-progress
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
