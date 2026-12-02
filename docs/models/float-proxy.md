# Model: SEC cover price proxy

Updated: 2026-12-02. Commit: not committed yet.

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

## Outputs
`fa dcf float-proxy show` gives one line for each company-year. `fa dcf float-proxy check` gives one page: coverage, level, returns, filter test, level bias 2017 to 2023, filing delay.

## Assumptions
No record yet. The thresholds above are set before the measurement and are not fitted to it.

## Limits
- A float excludes the shares of affiliates: for a float below 2 billion USD the proxy is about 0.7 of the close.
- The float date is the end of the second fiscal quarter. The filing is about 240 days later (median). A proxy is public only after the filing.
- The filter does not catch an error below 10 times, or a wrong float in two or more years in a row (for example a float in thousands every year).
- A split between the float date and the date of the count is not corrected.
- The Pearson correlation of simple returns is dominated by the rows with a scale error: use the Spearman values.

## Code and command
| What | Path or command |
|---|---|
| Code | `rust/src/dcf/float_proxy.rs`, `rust/src/dcf/float_proxy_check.rs` |
| Command | `fa dcf float-proxy check --cache DIR --tickers-file F [--tickers-file F2]`; `fa dcf float-proxy show TICKER` |
| Tests | `cargo test --manifest-path rust/Cargo.toml --locked --lib float_proxy` |

## Review status
Not reviewed. Ticket `T-20261202-sec-float-proxy`; Quality and Risk validates the page.
