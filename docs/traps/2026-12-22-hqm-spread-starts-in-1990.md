# The HQM spread starts in 1990-01, not with the HQM files in 1984-01

*Trap:* The HQM files give rates from 1984-01. The spread is HQM 10Y less the mean UST 10Y of the month, and the Treasury
daily par yield files start in 1990. So the spread has no value before 1990-01. Record R1 of the E7 design page
(section 5, item 2) computes the start of the challenger window as 1989-04 "if HQM starts 1984-01". By the same rule
(first month of the spread, plus 3 months, plus 60 months) the start is 1995-04.

*What to do:* Use the first month that `fa macro hqm-spread` prints. Do not fill 1984 to 1989 from another series: that is a
change of the definition, and it needs a new record.

*Evidence:* `fa macro hqm-spread` of 2026-12-22 (442 months, 1990-01 to 2026-10); `rates::treasury_first_year`; the error
text of `bonds::Rates::hqm_basis`.
