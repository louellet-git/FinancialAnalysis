# Model: SEC cover price proxy

Updated: 2026-12-02. Ticket: `T-20261202-sec-float-proxy`.

## Purpose
Give a price for a company that has no daily price (a company that left the market). The price comes from the cover of the 10-K: the public float divided by a share count. It is a measurement tool for a price route. No model reads it yet.

## Inputs
| Input | Source | Note |
|---|---|---|
| Public float | `dei:EntityPublicFloat` in `company_facts.json.gz`, forms 10-K, 10-K405, 10-KT | First filing for each `end` (the float date) |
| Count (i) | `dei:EntityCommonStockSharesOutstanding`, same accession number | Values of several classes add up |
| Count (ii-a) | `us-gaap:CommonStockSharesOutstanding`, `end` nearest to the float date, at most 120 days | |
| Count (ii-b) | `us-gaap:WeightedAverageNumberOfSharesOutstandingBasic`, same rule | Shortest period when two tie |
| Splits | `_corporate/splits.csv` | Splits after the date of the count, up to the last date of the price file |
| Close (check only) | `prices.json` (adjusted for splits) | Close on or before the float date, at most 7 days |

## Method (short)
1. Proxy price P = float / (count x splits after the date of the count). It is on the basis of the price files.
2. The scale flag uses SEC facts only (never a price): `float_huge` (float above 1e14), `float_units` (float below 1e6 with more than 1e7 shares), `price_range` (float / count below 0.05 or above 25,000), `price_jump` (P more than 10 times above or below the proxy of both neighbour years; 30 times with one neighbour; a neighbour with another flag does not count).
3. The check compares P with the close: level, 1-year and 3-year returns, and the filter test. A real error is |log(P / close)| > log 5.
4. The filter thresholds were set by the author before the measurement. They are not pre-registered: no commit holds them before the run (they are in the work-in-progress commit c194867).

## Outputs
`fa dcf float-proxy show` gives one line for each company-year. `fa dcf float-proxy check` gives one page: coverage, level, returns, filter test, level bias 2017 to 2023, filing delay.

## Assumptions
Record: `docs/assumptions/A-205-sec-float-proxy.md`.

## Limits
- A float excludes the shares of affiliates: for a float below 2 billion USD the proxy is about 0.7 of the close.
- The float date is the end of the second fiscal quarter. The filing is about 240 days later (median). A proxy is public only after the filing.
- The filter does not catch an error below 10 times, or a wrong float in two or more years in a row (for example a float in thousands every year).
- A split between the float date and the date of the count is not corrected.
- The check covers the names of today (survivors). The error of the proxy for companies that left is not measured.
- The closes in the store exist for 2017 to 2025 only. The proxy is NOT validated for the float years 2008 to 2016 (about 5,000 company-years). These are the years of the version 6 blind cuts.
- Only rank statistics are usable. After the filter, 93 of 174 errors stay. The Pearson correlation of simple returns is about 0.00 on all rows and about 0.08 after the filter (count ii-b, 1 year): use the Spearman values.
- The Spearman value near 0.94 is close to an identity, because the float is shares times price. It tests the data quality, not the information in the proxy.
- The filter thresholds were set by the author before the measurement. They are not pre-registered.

## Rule of use
The proxy of a float date t becomes public only when the 10-K that prints it is filed (about 237 days after t). It may be used from that filing date on: as an outcome (for example the last return of a company that left), or as old public information at a later decision date (version 6: the signal at the filing date f uses the last proxy printed by f). It is never the price at its own float date t, and never a price before its filing.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/float_proxy.rs`, `rust/src/dcf/float_proxy_check.rs` |
| Command | `fa dcf float-proxy check --cache DIR --tickers-file F [--tickers-file F2]`; `fa dcf float-proxy show TICKER` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked --lib float_proxy` |

## Review status
Validated by Quality and Risk 2026-12-02, PASS-WITH-NOTES. The notes are in Limits and Rule of use. Ticket `T-20261202-sec-float-proxy`.
