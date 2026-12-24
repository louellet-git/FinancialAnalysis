# FRED files in the data store: inventory of 2026-12-23

Ticket `T-20261121-fred-local`. This document records the decision for each FRED file. It removes no file and no code.
The removal is a later step, after the new readers are on `main`.

Basis:

- Store folders read on 2026-12-23: `macro/fred/` has 15 CSV files and `SOURCE.md`. `bonds/` has `SOURCE.md` and
  `treasury_hqm/` only. **It has no `fred_*.csv` file** (the FRED copies left on 2026-11-21).
- Publisher and terms class: `macro/fred/SOURCE.md` (class as the FRED series page showed it on 2026-11-21) and
  `docs/DATA-SOURCES.md`. No publisher site was read again for this document.
- Readers: a search of `rust/src`, `rust/mapcheck/src`, `trading/`, `analysis/` and `financial_analysis/`. "No reader"
  means that no program reads the file. A dated note in `analysis/macro/` that used a value is not a reader.

PD = "Public Domain: Citation Requested". BLS = Bureau of Labor Statistics. BEA = Bureau of Economic Analysis.
Board = Board of Governors of the Federal Reserve System.

## The 15 files

| File | Code that reads it | Publisher, terms class | Decision |
|---|---|---|---|
| `PAYEMS.csv` | no reader | BLS, PD | In work at Technology (branch `claude/official-series`) |
| `CPIAUCNS.csv` | `rust/src/dcf/market.rs:408-416` (`fa dcf market --cpi FILE`); used in `rust/src/dcf/market_score.rs` | BLS, PD | In work at Technology (branch `claude/official-series`) |
| `TB3MS.csv` | `rust/src/macro_test/signal_b.rs:274` (fixed path); `rust/src/dcf/market.rs:397-422` (`--tb3ms FILE`); the path is also in `trading/hypotheses/e7-signal-b-v1.toml:50` | Board (H.15), PD | In work at Technology (branch `claude/official-series`). See question 2 |
| `DFII10.csv` | `rust/src/macro_test/mod.rs:413` (`fa macro premium-test --dfii10 FILE`, optional) | Board (H.15), PD | In work at Technology (branch `claude/official-series`). `fa rates derived` on `main` already gives the same series from the Treasury real curve, from 2003 |
| `UNRATE.csv` | no reader | BLS, PD | Same publisher and form as a series in work: add BLS id `LNS14000000` to that reader |
| `CES0500000003.csv` | no reader | BLS, PD | Same publisher and form as a series in work: add BLS id `CES0500000003` to that reader |
| `GS10.csv` | `rust/src/dcf/market.rs:397-422` (`--gs10 FILE`) | Board (H.15), PD | Same publisher and form as a series in work: add the H.15 10-year monthly series to that reader |
| `GDPC1.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `GDPA.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `PCEPI.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `PCEPILFE.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `PCEC96.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `C275RC1A027NBEA.csv` | no reader | BEA, PD | Original source exists, no reader: drop |
| `RSAFS.csv` | no reader | U.S. Census Bureau, PD | Original source exists, no reader: drop |
| `ICSA.csv` | no reader | U.S. Employment and Training Administration, PD | Original source exists, no reader: drop |

"Drop" means: remove the store copy and build no reader now. A later model that needs a series gets a reader of the
original publisher then (the BEA API needs a key; the study of the ticket, 2026-11-21).

## FRED series that are not in the store

| Series | Code that reads it | Publisher, terms line that the repo recorded | Decision |
|---|---|---|---|
| T10Y3M, T10YIE | `fa macro premium-test --t10yie FILE` (T10YIE only) | Federal Reserve Bank of St. Louis: "Copyrighted: Citation Required" | Replaced on `main` by `fa rates derived` (T10Y3M from 1990) |
| HQMCB1YR to HQMCB30YR (8, `bonds/fred_*`) | `rust/src/sync/runner.rs:434-446` still downloads them (`fa sync`, data set `fred`) | U.S. Treasury, PD | Replaced on `main` by `fa bonds hqm get`. See question 3 |
| ICE BofA indexes | no reader | ICE: "The terms do not permit a stored copy, and FRED keeps 3 years only" | Third-party copyright, no free original source: drop (done) |
| Moody's AAA, BAA, AAA10Y, BAA10Y | no reader | Moody's: "The terms do not permit a stored copy" | Third-party copyright, no free original source: drop (done) |
| NFCI | no reader | Chicago Fed: a reproduction of its written materials is allowed only when it is not for private or commercial gain; no data licence | Third-party terms: drop (done; the premium design does not use it) |
| STLFSI4 | no reader | Federal Reserve Bank of St. Louis: "Copyrighted: Citation Required" | Third-party copyright: drop |
| SAHMREALTIME | no reader | C. Sahm (a person): PD on FRED, but a third party | Drop. It can be computed from UNRATE (with revised values, not first values) |
| A0292AUSA380NNBR, A02082USA374NNBR | no reader | NBER: "Copyrighted: Citation Required" | Third-party copyright: drop |
| M13002US35620M156NNBR | `rust/src/dcf/market.rs:397-422` (`--nber FILE`) | NBER: "Copyrighted: Citation Required"; the NBER site does not permit bots | Needs a decision (question 1) |

## Needs a decision

State on 2026-12-23: questions 1 and 4 have an answer (below each question). Questions 2 and 3 are open for the removal step.

1. **NBER commercial paper rate (Head of Economics, users).** `fa dcf market --score` needs `--nber FILE` for the bill
   rate before 1934. There is no permitted original source. Do we keep a local copy on one machine only, use the JST
   bill rate as a variant (ticket text), or freeze the recorded result and do no more runs?
2. **Signal B data path (Head of Economics).** The pre-registered file `trading/hypotheses/e7-signal-b-v1.toml` names
   `<cache>/macro/fred/TB3MS.csv`, and `signal_b.rs` reads that path only. When the FRED file leaves, the reader must
   read the new file. Is an equality check of the two files, with a record, sufficient for this change of path?
3. **The live FRED paths (Head of Technology).** `fa sync` (data set `fred`) still downloads the 8 HQMCB series into
   `bonds/fred_*.csv`, and `fa rates fred` and `fa rates check` still ask FRED. The daily store workflow uses `--only`
   without `fred`, so it does not write them. A `fa sync` with no `--only` does. Does the removal step also remove the
   data set `fred`, and do these two commands stay?
4. **Two records disagree (Quality and Risk).** The ticket says that the FRED terms do not permit a stored copy.
   `docs/DATA-SOURCES.md`, section "FRED series and the SPF in the private store" (2026-11-30), permits a private store
   copy of agency series. Which rule is correct for the 15 files before the new readers are on `main`?

## Answers (2026-12-23)

- Question 1, Head of Economics: no change. The NBER file is a local copy only and is not in the store. `--nber FILE` stays an
  optional input of `fa dcf market --score`. Economics plans no new run with it; the JST bill rate is the variant for a new
  run of the long history.
- Question 4, Quality and Risk (gate of pull request 616, 2026-12-23): a store copy of a series of a U.S. government agency
  that came through FRED is accepted, with the publisher named and the words "through FRED". No series of a third party
  through FRED goes on a page. So the 15 files can stay in the private store until the new readers are on `main`. This
  answer covers the series of a U.S. government agency only (all 15 files are of this type). A series of a third party
  follows its own terms class in the table above, not this answer.
- Question 3, Head of Technology (2026-12-23): the data set `fred` leaves `fa sync`. `fa rates fred` and `fa rates check`
  stay until `rust/src/rates.rs` is free.
