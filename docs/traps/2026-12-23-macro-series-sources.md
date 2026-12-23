# Macro series: the Board ends the H.15 package, and the BLS refused the program

*Trap 1:* The Federal Reserve Board removes the preformatted data packages on 2027-03-31. `fa sync --only macro` reads
TB3MS and GS10 from one such package.

*What to do:* Change the reader (`rust/src/sync/official.rs`, `H15_URL` and `parse_h15`) before that date. The
announcement names the XML download of the Board's statistical release pages, or FRED (its terms do not permit a stored
copy). Make the equality check of a new source again.

*Evidence:* `https://www.federalreserve.gov/datadownload/Choose.aspx?rel=H15`, "Updates to the Data Download Program
(DDP)" of 2026-11-12, read 2026-12-23.

*Trap 2:* The BLS refused the program on 2026-12-23. `www.bls.gov` answered HTTP 403 (a text against automated
programs), so the terms were not read. `api.bls.gov` said that the daily limit was used up, with HTTP 200 and the status
`REQUEST_NOT_PROCESSED`: a client that reads the HTTP code only does not see the refusal.

*What to do:* Decision: no BLS series until the terms can be read and a real read is good. The CPI of
`fa sync --only rates` continues. Do not change the client name and do not use a second route.

*Evidence:* one request for `https://www.bls.gov/bls/linksite.htm` and one BLS API request, 2026-12-23;
`rust/src/rates.rs`, `parse_bls_json`; `docs/HIDDEN-ASSUMPTIONS.md` #129.
