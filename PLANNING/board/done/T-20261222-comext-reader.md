---
id: T-20261222-comext-reader
title: "Supply map: a reader of Eurostat Comext trade flows by code, for any commodity"
area: data
status: done
owner:
requested_by: louellet-git
head: technology
order: 9
story: E7.S6
branch:
created: 2026-12-22
acceptance: "One command reads the monthly flows of a list of trade codes (value and quantity by EU country, partner and direction) from Eurostat Comext, data set DS-045409, into the table `flows` of the design page, with the source and the read date in each row; the code list is an input, not code; tests with fixed files, no network; one real run for cobalt; a row in `docs/DATA-SOURCES.md` with the terms read."
---
Order of the Head of Staff, 2026-12-22 (22:22 UTC). Design: `analysis/macro/2026-12-22-e7-supply-map-design.md`, sections 1, 3 and 6 (Head of Economics of `louellet-git`).
Place: after `T-20261222-window-guard` and after `T-20261222-price-source-stop`.

- Use the skill `data-source-onboarding`: read the documentation and the terms first.
- The quantity of Comext is in 100 kg; the table has kg. The kg of contained metal comes from the grade in the file of the commodity.
- Not in this ticket: the readers of UN Comtrade and US Census (Economics checks first if a key is necessary), and the PDF tables of the DRC (not decided).
- No price level and no price series of cobalt on a page of this repo (gate of Quality and Risk).

**Parked.** Decision of the Head of Staff, 2026-12-22, 23:34 UTC: the cobalt pilot is complete as a page and two tables (pull request 603), the trade data comes with no key through the
Comtrade preview, and the price test cannot give a verdict before 2027. Do not build this reader.

**Closed with no build, 2026-12-29** (decision of the Head of Staff). The reason is in the paragraph above. A second commodity starts a new ticket.
