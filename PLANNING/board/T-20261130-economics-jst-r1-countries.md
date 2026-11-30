---
id: T-20261130-economics-jst-r1-countries
title: The JST R1 page names every country of the file with its state and reason
area: code
status: in-progress
owner: louellet-git
requested_by: louellet-git
head: economics
order: 1
branch: econ/jst-r1-countries
created: 2026-11-30
acceptance: `fa dcf market --jst FILE --r1-only` prints one line for each country of the file (in the primary, out by R-0, not in the design list, or no covered pair with the missing input named); a test with a fixture shows a country that passes R-0 but has no covered pair; no reading rule changes.
---
The first R1 run on the JST R6 file (2026-11-30) showed the USA, Canada and Ireland as "in" at R-0, with no covered
pair and no reason on the page. Quality and Risk (2026-11-30): this is a silent drop of a country, to be fixed in the
reporting code, with a test; no reading rule changes.
