# Point-in-time universe: what exists and what the store has

Ticket: `T-20261130-m1-pit-universe`. Date of the measurement: 2026-11-30. Owner word of the same day: "all stocks, that did poorly and
well. We don't want survivor bias".

This page measures. It does not fix. No bulk download was made. The requests of this work: 1 file of GitHub (the S&P 500
member list, SHA-256 checked), and to the SEC: 1 file `company_tickers_exchange.json`, 24 files `full-index/YYYY/QTRn/form.gz`
(4 quarters of each of 6 sample years) and 294 filing lists `submissions/CIK##########.json`. All went through the paced SEC
client with the honest User-Agent (about 4 requests a second, under the SEC limit of 10). The raw files are in `data/local/_universe/`
(git-ignored, about 140 MB), not in the store.

Commands: `fa universe fetch` (the requests; a cached file is not asked again), `fa universe coverage` (no request),
`fa members coverage` (no request).

## 1. The universe by year: filers with a listed common stock

**The proxy.** The SEC has no free list of past listings. The proxy is: the filer filed a 10-K and a 10-Q in the year (from the four
full-index files of the year). This removes asset-backed trusts, which file no 10-Q. The sample then checks a second sign of a
listing: a Form 8-A12B, 25, 25-NSE or 15-12B (a class registered on, or removed from, an exchange), or a Nasdaq, NYSE or CBOE ticker now.

"Exists now" = the CIK has a Nasdaq, NYSE or CBOE ticker in `company_tickers_exchange.json` today. "OTC now" = an OTC ticker.
"Does not exist now" = no ticker today (bought, failed, deregistered, or a filer with no ticker).

| Year | 10-K and 10-Q filers | exists now | OTC now | does not exist now | with facts in the store | with a price file to 2026-11-20 |
|---|---|---|---|---|---|---|
| 2004 | 6,799 | 1,376 | 84 | 5,339 | 936 (14%) | 549 |
| 2008 | 7,086 | 1,707 | 137 | 5,242 | 1,081 (15%) | 629 |
| 2012 | 7,859 | 2,049 | 338 | 5,472 | 1,183 (15%) | 675 |
| 2016 | 6,704 | 2,454 | 376 | 3,874 | 1,375 (21%) | 762 |
| 2020 | 5,774 | 2,928 | 454 | 2,392 | 1,601 (28%) | 852 |
| 2024 | 5,870 | 3,715 | 652 | 1,503 | 1,854 (32%) | 935 |

The store has 2,481 CIKs with company facts. All of them exist now (the store has no folder for a company that left). So the
"with facts" column is a subset of "exists now" (or "OTC now").

**Listed common stock only (the estimate).** In the sample (50 filers of each year, every k-th CIK, so a sample error of about
plus or minus 7 points on a share), the share of "does not exist now" filers with a sign of an exchange listing is 20/42 in 2004,
23/37 in 2008, 19/40 in 2012, 18/32 in 2016, 15/26 in 2020 and 8/12 in 2024. The estimate of the listed universe is
"exists now" plus "does not exist now" times that share:

| Year | exists now | does not exist now (estimate) | together (estimate) |
|---|---|---|---|
| 2004 | 1,376 | about 2,580 | about 3,960 |
| 2008 | 1,707 | about 3,340 | about 5,050 |
| 2012 | 2,049 | about 2,760 | about 4,810 |
| 2016 | 2,454 | about 2,390 | about 4,850 |
| 2020 | 2,928 | about 1,640 | about 4,570 |
| 2024 | 3,715 | about 1,440 | about 5,150 |

**Error of the proxy.**
- "Exists now" counts each CIK with a listed ticker, also an ETF trust, a SPAC unit or a preferred share. The count is high.
- A listing before 1996 may have no Form 8-A12B on EDGAR, so the "gone" share is a floor. A debt-only or preferred-only listing has
  an 8-A12B, so the share also counts those. The two errors go in opposite ways; the size is not measured.
- The sample is small. A bigger sample (200 a year) costs 150 more requests a year and is the first step to a tighter number.
- The count is of CIKs, not of tickers. A company with two share classes is one CIK.
- A fund or a limited partnership with a 10-K and a 10-Q is in the filer count.

**Exit reason (sample, "does not exist now" filers; by program from the filing list: 8-K item 2.01, 8-K item 1.03, Form 25, Form 15).**

| Year | gone in the sample | bought (2.01) | failed (1.03) | delisted (Form 25 only) | deregistered (Form 15 only) | no exit form |
|---|---|---|---|---|---|---|
| 2004 | 42 | 12 | 3 | 10 | 14 | 3 |
| 2008 | 37 | 10 | 2 | 10 | 8 | 7 |
| 2012 | 40 | 10 | 1 | 8 | 11 | 10 |
| 2016 | 32 | 11 | 1 | 7 | 3 | 10 |
| 2020 | 26 | 17 | 1 | 2 | 2 | 4 |
| 2024 | 12 | 4 | 1 | 4 | 0 | 3 |

Reading: the program finds a reason for most gone filers (about 70 to 90%). "Bought" is the largest group. A Form 25 alone does not
split "failed" from "moved to another market" (a move keeps filing, so it is a case of "exists now" only if the new ticker is in the file).
The list `filings.recent` holds the last 1,000 filings or more, so the exit forms of a gone company are in it. The item 1.03 test finds a
bankruptcy only if the company filed the 8-K; a company that failed silently is "no exit form" or Form 15.

## 2. The S&P 500 group (inside the universe)

Window 2004-04-02 to 2026-08-18 (the last row of the member file; there is no row after it).

| | today's list | removed |
|---|---|---|
| distinct tickers | 503 | 488 |
| a store folder | 500 | 128 |
| SEC company facts | 500 | 128 |
| a CIK found with no network | 500 | 159 |
| daily prices | 499 | 56 |
| dividends | 0 | 0 |

(Total 991 distinct tickers.) CIK with no network = the store file `_sec/company_tickers.json` (today's tickers) or the `cik` field in a facts
file. A removed name that is in neither needs the SEC name history.

Ticker traps: 2 class-share tickers (BRK-B, BF-B); 36 tickers with two or more member spells; 159 removed tickers resolve today to a folder
or CIK (the ticker may belong to another company now); 329 removed tickers resolve to nothing (delisted or renamed). Ambiguous removed
tickers (resolve today, or two spells): 165 of 488. FB (member 2013-12-23 to 2022-06-08) has no store folder; META has one.

Share of member-days (weekdays) with data on that date (what a backtest could use today):

| Year | facts | prices | both |
|---|---|---|---|
| 2004 to 2015 | 56% to 74% | 0% | 0% |
| 2016 | 76.7% | 8.4% | 8.4% |
| 2017 | 79.1% | 72.9% | 72.9% |
| 2020 | 86.6% | 82.4% | 82.4% |
| 2024 | 95.1% | 93.9% | 93.9% |
| 2026 | 98.4% | 98.2% | 98.2% |
| all years | 76.2% | 37.5% | 37.5% |

The "facts" share before 2009 overstates what is usable: the SEC company facts start with the XBRL filings (about 2009 for large
companies, 2011 for small ones). The member-days of 2004 to 2008 have no facts for any name, also those with a folder. The command
does not take this out; each reader must do it. The CSV of `fa members coverage --csv FILE` has one row for each of the 991 tickers.

## 3. The gaps, and the candidate source for each

| Gap | Size | Candidate source (from `docs/DATA-SOURCES.md`) | Limit |
|---|---|---|---|
| No CIK for a removed name | 329 of 488 removed S&P tickers; for the wide universe all "does not exist now" filers have a CIK (the index lists CIKs, not tickers), but no ticker | SEC submissions by CIK (`tickers`, `formerNames`) and the full-index by CIK; the CIK of a removed name comes from the filing index, the ticker from the members file by name match | A match of ticker to company at a date needs the name history; the SEC gives former names, not former tickers. A hand check of a sample is needed |
| No facts | removed S&P names: 360 of 488 have no folder; gone filers: all (the store has none) | SEC company facts by CIK (`data.sec.gov/api/xbrl/companyfacts`), the same source as today | Only XBRL filings: no facts before about 2009 for anyone. About 160 KB (gzip) for each company: see section 5. The no-bulk rule: see section 6 |
| No prices before 2016-11 | all names, all years before 2016-11 (the store prices come from the Nasdaq site, 10 years) | Tiingo (more than 30 years; key needed; free plan: 50 requests an hour, 1,000 a day, 500 unique symbols a month, internal use only, #207) | A key is not set in this cloud session. 500 symbols a month: a 1,000 name panel takes 2 months. A Tiingo ticker for a delisted company: not tested (see below) |
| No prices for a delisted name | removed S&P: 432 of 488 have no price file; wide universe: every "does not exist now" filer, about 1,400 to 3,300 in a sample year | Tiingo free tier (said to hold delisted names: not tested in this repo). Yahoo chart: a delisted ticker gives no data in general; HTTP 429 all day on 2026-11-19 (#141); terms not read. Nasdaq site: live names only. Alpaca: from 2020 only, live names. Stooq: a page that needs JavaScript (HIDDEN-ASSUMPTIONS, the Stooq line); the program does not run it, terms not read | **No free source with permitted terms is checked for delisted prices.** The hole: every price of a name that does not exist now (about 30% of the 2024 filers, about 60% of the 2004 filers by the count above), and every price before 2016-11 for all names. I do not fill it with a guess |
| No dividends | all names (the store has only `URA/distributions.json`) | Yahoo chart `events=div` for live names (one request for the full history; terms not read; 429 risk). Tiingo gives `divCash` in the daily file (same key limit). SEC facts have dividends declared per share for XBRL filers (a different measure: declared, not paid on a date) | A delisted name has no dividend source here. Total returns of the backtest stay price returns until a source exists |
| Splits | `_corporate/splits.csv` has 327 rows, live names only | Alpaca corporate actions (the source of the file) | Live names; a split of a gone name is in no file |
| Reason of the exit | not stored | Form 25, Form 15, 8-K item 2.01 and 1.03 from the submissions lists (sample above: 70 to 90% found) | Needs one request for each company, and the lists must be kept (about 100 KB each, not trimmed) |
| Member list after 2026-08-18 | 3 months | the same file, a later commit | One request, new pinned commit and SHA-256 |

## 4. Prices for the companies that do not exist now: answer

**Correction, 2026-12-23 (Head of Fundamental Research).** The answer below is old for the years from 2016. The Alpaca feed `sip` (free plan, data older than 15 minutes) gives
bars of companies that left, from 2016-01: 196 of 200 random inactive symbols of NYSE, Nasdaq and AMEX. For 100 takeovers with a link by name, the last bar is within days of the Form 25 in 97.
The asset list of Alpaca does not have each old symbol, so the link from a company to its symbol is open. The feed `iex` starts in 2020. The rule of 2026-12-22 stays: read at run time,
no stored copy (`docs/DATA-SOURCES.md`). Details: `trading/research/2026-12-23-niches.md`, section 4. No source is known for the years before 2016.

No source that this repo uses, and whose terms the repo has read and allows, gives the daily prices of delisted companies.
- Nasdaq site, Alpaca: live names only (Alpaca from 2020).
- Yahoo: a delisted ticker is mostly empty; the host answers HTTP 429 to this client; terms not read.
- Tiingo: the best candidate (long history, a documented API, a key). That its free plan holds delisted names, and under which
  ticker, is **not tested**. One test costs 1 request for a known delisted name. The key is not set here.
- Stooq: not usable (a JavaScript page; terms not read).
- The size of the hole: for the S&P 500 group, 432 removed tickers, and 62.5% of all member-days (all days before 2016-11 plus the removed names after).
  For the wide universe, the "does not exist now" filers of the table above, a number between 1,400 (2024) and 5,300 (2008) filers a year in the filer count, and between 1,400 and 3,300 in the listed estimate.

## 5. Cost for 5 to 10 times today's companies

Today: 431 scored, panel 230 s, 18 MB, backtest 1.9 s with the panel; the store has 2,508 ticker folders, 411 MB of company facts
(gzip, about 164 KB a company) and about 245 KB of prices a company (10 years, plain JSON).

| | today | 5 times | 10 times |
|---|---|---|---|
| scored companies | 431 | about 2,150 | about 4,300 |
| panel build (linear; one machine) | 230 s | about 19 min | about 38 min |
| panel file | 18 MB | about 90 MB | about 180 MB |
| backtest with the panel (linear; a cross-section step may be more) | 1.9 s | about 10 s | about 19 s |
| company facts for 12,500 / 25,000 companies (the store has 2,508 folders) | 411 MB | about 2.0 GB | about 4.1 GB |
| facts requests at 4 a second | | about 52 min for 12,500 | about 104 min for 25,000 |
| prices with 25 years, gzip about one fourth | 0.6 GB | about 2 GB for 12,500 | about 4 GB for 25,000 |

A gone company has fewer filings, so its facts file is smaller than the average: the numbers are an upper bound for the gone part. The
panel numbers assume a linear cost; no run at that size was made. The store repo is private on GitHub; a store of 5 to 8 GB is a size
question for the owner (the clone time of each session, and the GitHub limits).

## 6. Rule questions (not gone around)

1. **No bulk download** (`CLAUDE.md`, Data). The wide universe needs company facts for thousands of gone CIKs (a few thousand requests,
   about 1 to 2 hours at 4 a second, under the SEC limit). Only the Head of Technology writes the store. Question for the owner: may the
   Head of Technology run one planned, paced SEC download for the filers that the filer-count above lists, for a fixed set of years?
2. **Tiingo terms and limits.** "Internal use only" and 500 unique symbols a month. A panel of 1,000 delisted names takes 2 months of the
   free plan; a paid plan needs the owner. Question: pay for one month, or accept a slow start?
3. **Yahoo and Stooq terms** are not read. They cannot be used for delisted prices until read.
4. **Definition of the universe.** The proxy counts about 4,000 to 5,000 filers a year, with funds and preferred shares inside. Question
   for the owner: is "10-K and 10-Q filer with an exchange listing sign" enough, or must the universe be common stock only (needs the
   cover page or the SIC code of each filer)?

## 7. Next steps (small)

1. One Tiingo test on a known delisted ticker (1 request; needs the key).
2. A sample of 200 filers a year (about 150 more requests a year) for a tighter exit and listing share.
3. For the S&P removed names: the CIK by the SEC filing index and a hand check of the 165 ambiguous tickers.
