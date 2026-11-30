---
id: T-20261130-two-values-command
title: Build one command that gives the internal value and the mark-to-market value of a stock, with the one page
area: engine
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: fundamental
order: 0.016
branch: claude/two-values
created: 2026-11-30
acceptance: `fa dcf price TICKER` gives, from the newest data, the internal value, the mark-to-market value (premium of the S&P 500 list without the stock, on the price date), the price, the position between the lower and the higher value, the stock against the list and its sector, and the P10 to P90 of our model, and writes the one page; a test shows that the price of the stock does not move the market premium.
---
Story E3.S6, part C of the design `analysis/priors/mark_to_market_design_2026-11-30.md` (Quality PASS). Words of the
person: "When I tell you to price I want you to use the DCF valuation engine that we produced using up to date info";
"I want a one pager"; "Proceed with work" (`chiefs/louellet-git/staff/RECORD.md`). Notes of the gate for the build:
the section 6 paragraph of the design word for word in the model document; "band too narrow" when the two values are
almost equal.
