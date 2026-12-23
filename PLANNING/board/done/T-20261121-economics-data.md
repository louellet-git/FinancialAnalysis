---
id: T-20261121-economics-data
title: Put the macro series of the Head of Economics in the data store
area: importer
status: done
owner: louellet-git
requested_by: louellet-git
head: technology
order: 3
story: E5.S2
branch:
created: 2026-11-21
acceptance: The store has the FRED series below with their dates, the ALFRED vintages of the labor, GDP and PCE series, EFFR and SOFR of 2025, and the Cboe VX settlements of 2026-08-20 and 2026-10-06; `SNAPSHOT.md` lists them; the Head of Economics reads them with no request.
---
Request of the Head of Economics (2026-11-21, not urgent).
- FRED: PAYEMS, UNRATE, ICSA, CES0500000003, GDPC1, PCEPI, PCEPILFE, PCEC96, RSAFS, NFCI, STLFSI4,
  SAHMREALTIME, T10Y3M, BAMLC0A0CM, BAMLH0A0HYM2. ALFRED vintages of the labor, GDP and PCE series.
  FRED needs a key. In a cloud session the key goes through the secure credential form (never a file or a
  chat); ask the person first. Check the FRED terms for a public copy of each series (some ICE series have
  limits), and keep a series out of the public store if the terms do not permit it.
- EFFR and SOFR of 2025: a cache file for `fa rates nyfed` (it moved here from the closed `T-20261120-store-arb-data-rest`).
- Cboe VX settlement files of more dates (at least 2026-08-20 and 2026-10-06): with item 2 of the same ticket.
- Done on 2026-11-21: the Treasury nominal and real files of 2025 (store commit 33d673b).

## Long history (second request of the Head of Economics, 2026-11-21)
For `T-20261121-dcf-engine-backtest` (Fundamental Research; owner word of 03:17 UTC: "look for as long of data
as you have") and `T-20261121-economics-long-history`. Ranked; each needs a check of its terms for a public copy
before it goes into the store (skill `data-source-onboarding`):
1. Shiller `ie_data.xls` (Yale): monthly S&P composite price, dividends, earnings, CPI and the 10-year rate from 1871.
2. FRED BAA, AAA (from 1919; Moody's terms), TB3MS (from 1934), GS10 (from 1953), CPIAUCNS (from 1913).
3. NBER Macrohistory: short rates before 1934 (commercial paper, call money).
4. Jorda-Schularick-Taylor Macrohistory database (17 countries, 1870-2020; its licence).
5. Bank of England, "A millennium of macroeconomic data" (UK consol yields).
6. Damodaran implied equity risk premium history (annual from 1960).
The files are small (monthly or annual): one request each, no bulk download.

## Older daily stock prices (request of Fundamental Research, 2026-11-21)
Prices of `sp500.txt` and `next500.txt` from 2009-01-01 (the Nasdaq files start on 2016-11-18; Nasdaq gives at
most 10 years; Yahoo refuses the cloud). The person said no to Tiingo (its terms forbid a public copy) and asked
for a better source. Research of free sources with open terms is running.

2026-12-22 (Head of Technology): the Cboe VX settlement files of this ticket are out: no Cboe file is permitted in the store. Do this
ticket together with `T-20261121-fred-local`: each series from its original publisher.

## Close of the ticket, 2026-12-23 (Head of Economics of louellet-git, the requester; order of the Head of Staff of 00:42 UTC)
One decision for each item. "Drop" means: no design or command of Economics reads it today; a new need opens a new ticket.

| Item | Decision | Reason or where it is now |
|---|---|---|
| PAYEMS, CPIAUCNS, TB3MS, DFII10 | In work at Technology | From the original publisher, branch `claude/official-series` (`T-20261121-fred-local`) |
| UNRATE, CES0500000003, GS10 | Asked of Technology on 2026-12-23: add the id to the same reader | Same publisher and form (BLS, Board H.15) |
| T10Y3M, T10YIE | Done | `fa rates derived`, from the Treasury curves (PR of 2026-11-21) |
| ICSA, RSAFS, GDPC1, PCEPI, PCEPILFE, PCEC96 | Drop | No model reads them. The monthly brief reads a release at its publisher and gives the address |
| SAHMREALTIME | Drop | It can be computed from UNRATE if a page needs it |
| NFCI | Drop | Chicago Fed terms do not permit a stored copy (recorded in `T-20261121-fred-local`) |
| STLFSI4, BAMLC0A0CM, BAMLH0A0HYM2, BAA, AAA | Drop | Third-party copyright (St. Louis Fed, ICE BofA, Moody's). Credit: the Treasury HQM curve (`fa bonds`, `fa macro hqm-spread`) |
| ALFRED vintages (labor, GDP, PCE) | Drop | The FRED and ALFRED terms do not permit a stored copy. The designs say "latest values, not real-time" where it matters |
| EFFR and SOFR of 2025 | Done in the code | `fa rates nyfed --from D --out FILE` writes the history in one file (this pull request). The store copy is a step of the Head of Technology; the New York Fed terms permit a stored copy with their notices |
| Cboe VX settlement files | Out | No Cboe file is permitted in the store (Head of Technology, 2026-12-22) |
| Long history 1: Shiller `ie_data.xls` | Done | In the store, `macro/shiller` |
| Long history 2: TB3MS, GS10, CPIAUCNS | See the first two rows | - |
| Long history 3: NBER short rates | Drop | The NBER site does not permit bots; the JST bill rate is the variant |
| Long history 4: Jorda-Schularick-Taylor | Done | Local copy only (its licence); reader and score on main (PR 364, 376, 379, 380) |
| Long history 5 and 6: Bank of England, Damodaran history | Drop | No design asks for them now |
| Older daily stock prices (request of Fundamental Research) | Not of this ticket any more | Prices are under `T-20261222-price-source-stop` and the price tickets of Technology. Fundamental Research opens a new ticket if it still needs prices before 2016 |
