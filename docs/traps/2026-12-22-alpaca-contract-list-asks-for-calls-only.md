# `Client::contracts` of Alpaca asks for calls only

*Trap:* `market/alpaca.rs` puts `type=call` in the address of the contract list. `Client::contracts` therefore gives no put.
`option_history::AlpacaHistory::contracts` uses it, so the surfaces of `fa options history` from Alpaca have calls only, and
the forward from put-call parity has no put (by the code; not measured on a stored file).

*What to do:* For calls and puts, call `Client::contracts_of_type` two times (`fa macro option-bars` does this). Before you use
a surface of `fa options history`, count its puts.

*Evidence:* `contracts_url_of_type` in `rust/src/market/alpaca.rs`; `AlpacaHistory::contracts` in
`rust/src/market/option_history.rs`; test `a_month_reads_calls_and_puts_from_the_two_read_paths`.
