---
id: T-20261130-two-values-command
title: Build one command that gives the internal value and the mark-to-market value of a stock, with the one page
area: engine
status: done
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.016
branch: claude/two-values
merged: 275
created: 2026-11-30
acceptance: `fa dcf price TICKER` gives, from the newest data, the internal value, the mark-to-market value (premium of the S&P 500 list without the stock, on the price date), the price, the position between the lower and the higher value, the stock against the list and its sector, and the P10 to P90 of our model, and writes the one page; a test shows that the price of the stock does not move the market premium.
---
Story E3.S6, part C of the design `analysis/priors/mark_to_market_design_2026-11-30.md` (Quality PASS). Words of the
person: "When I tell you to price I want you to use the DCF valuation engine that we produced using up to date info";
"I want a one pager"; "Proceed with work" (`chiefs/louellet-git/staff/RECORD.md`). Notes of the gate for the build:
the section 6 paragraph of the design word for word in the model document; "band too narrow" when the two values are
almost equal.

Built (2026-11-30): `fa dcf price TICKER` (`rust/src/dcf/auto_price.rs`), the outputs `--values-out` and `--less-out` of
`fa dcf premium-series` for the weekly run of Technology, the model document `docs/models/two-values.md`. The price
command uses the curve rule of the series (GSW at most 3 days old, else the par fit), so the page and the series agree
(IBM, 2026-11-20: internal value 174.63 in both; the premium without IBM 3.11% = s1_less_above of the series). Tests:
1213 + 17 + 1 and mapcheck 154 pass; clippy has no finding in the changed files. The IBM page is not for the person
yet: the current debt of the 10-Q is counted two times (`T-20261127-current-debt-two-times`, Technology).

Gate of 2026-11-30 (PASS-WITH-NOTES, 2 conditions, 5 notes), applied:
- C1: the close of the stock enters BOTH values through the equity weight (an existing rule of the engine). Size, IBM
  2026-11-20: 220.45 / 162.57 / 138.02 at 1/3, 1 and 3 times the close. In the model document and on the page; a test
  shows that with `equity_weight_one` both values stay, and prints the change without it. A decision for the next
  engine step (to the Head of Staff).
- C2: the IBM numbers. Store 2d4619d (GSW only to 2026-11-13, so the par fit of 2026-11-20): internal 174.63. Store
  48f0b33 (GSW of 2026-11-20): internal 171.31, mark-to-market 230.66 at 3.06%, position 0.90, the numbers of the
  reviewer. The same rule; the curve input differs. The page now prints the close that it took (its date).
- Notes: a test of the sector median; a list floor of 30 other stocks; the ticker named in an error of the engine;
  the sector marked "not point in time"; the list named on the page ("S&P 500" only for the default list); one line
  that the P10 to P90 is the range of the paths, not a value.
