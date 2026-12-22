# The Nasdaq site refuses our client, and a red update run looked like a normal day

*Trap:* From 2026-12-17 `api.nasdaq.com` gives no answer to the program: the connection stays open for about 30 s and then closes
(no HTTP status). `www.nasdaq.com/robots.txt` does the same. It is the same from the update machine of the store and from a
cloud container. The daily closes of the store then stopped on 2026-12-16 (399 of 503 tickers) and on 2026-12-15 (101 tickers and
SPY). The update run was red five times (12-17 to 12-22), but its commit text still said "prices", and no person got a message.

*What to do:* Do not change the client name and do not use a second route to the same site (Head of Staff, 2026-12-22). Do not use
a store close as the close of today: print its date. For a close after 2026-12-15, read Alpaca at run time, in memory
(`APCA_DATA_FEED=sip`). Do not replace a Nasdaq history with an Alpaca history: Nasdaq adjusts for a spin-off and Alpaca does
not. The IBM closes before 2021-11-04 differ by 3.3% (Kyndryl).

*Evidence:* log of the store runs 50203787192, 50426827396, 50523166247 and 50963613010: "nasdaq: unreachable", 2 requests a run; one
test request each to both hosts on 2026-12-22; a comparison of A, BRK-B, IBM and SPY on 2,531 common dates. Ticket
`PLANNING/board/T-20261222-price-source-stop.md`. The estimates come from the same site and have the same stop.
