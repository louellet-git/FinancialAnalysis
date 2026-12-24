# Alpaca writes BF.B; the store writes BF-B. One name in the store form makes a whole multi-symbol request fail

*Trap:* The store, the SEC lists and the benchmark lists of the DCF sleeve write a class share with a dash (`BF-B`, `MOG-A`,
`BRK-B`). Alpaca writes it with a dot (`BF.B`). `GET /v2/stocks/bars?symbols=...` with one name in the dash form gives
HTTP 400 "invalid symbol: BF-B" for the WHOLE request, not only for that name. A chunk of 100 names then has no bars.
On 2026-12-08 this removed the closes of the held names ADT, CAG and MGM. The sleeve stop was then NOT CHECKABLE, and the
breach gate stopped every sleeve at 11:18 New York.

*What to do:* Before each Alpaca request, change each name with `market::alpaca::api_symbol`. Keep each answer under the
name that you asked for: `alpaca_symbols_of` (`rust/src/trading/algo/cli.rs`) maps one Alpaca symbol to all the names
that it stands for. A unit test with only dot-free names does not find this. Put one dash name in the test list.

*Evidence:* GET of 2026-12-08: `symbols=ADT,BF-B` gives 400, `symbols=ADT,BF.B` gives 200 with both bars; the same for
`MOG-A` and `MOG.A`. Test `the_daily_closes_ask_alpaca_for_the_dot_form_and_keep_each_close_under_each_name`; PR 520;
ticket `PLANNING/board/T-20261201-s3-dcf-sleeve-orders.md`.
