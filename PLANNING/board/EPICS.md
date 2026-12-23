# Epics and stories

This page gives the board a shape: **epic → story → ticket**. The Head of Staff keeps it (owner word,
2026-11-21). The tickets stay one file each; this page only puts them in order. Rules: `README.md`.

- An **epic** serves one decision of the person. It has a condition that ends it.
- A **story** is one result that the person can use or check. It has one head that leads it.
- A **ticket** is one branch and one pull request (`README.md`).
- Status marks: **now** (in progress or in review), **next** (backlog, the order below), **hold** (waits for
  a result or a word of the person), **old** (the text does not agree with the repo now; rewrite or close).
- The order of the tickets in a story is the order of the work. The `order` field of a ticket is its place
  in the queue of its head.

## E1. Trade stocks from value

Decision: which stock trades the person places each week. Ends when: three reviewed proposals are ready each
Friday, from a rule that passed its test. State: **hold**. No rule has passed (rule A-009 is invalid; the trade rules failed, row V5; the blind test of
the model failed on 2026-12-03, row M6), and the person said "No trades until T1 passes".

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E1.S1 The engine is proven on past data | fundamental | `T-20261121-blind-projection-test` (T1 fails on revenue) → `T-20261121-trade-level-backtest`, `T-20261130-m3-pre2009-sources`, `T-20261202-gone-return-hole`, `T-20261201-fundamental-followups` | hold (the person paused it for E2.S1) |
| E1.S2 The backtest is fair | technology | `T-20261121-backtest-environment-2`, `T-20261121-backtest-10ka-vintage` | next |
| E1.S3 A rule for the side and the size | fundamental | `T-20261121-trade-side-rule` | closed 2026-12-22 (replaced by V5: no rule passed) |
| E1.S4 Weekly proposals | fundamental | `T-20261121-weekly-trade-proposals` | closed 2026-12-22 (no value now; it opens again with a rule that passed and the end of "No trades until T1 passes") |

Gap: no ticket says what the next candidate rule is after A-009. It comes from E1.S1.

## E2. Explain a market move by valuation

Decision: how the person reads a fall or a rise of the market. Ends when: one command gives the parts of a
move (new facts, time, rates, premium, growth, no model) for a list of stocks, and one report used it.

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E2.S1 The week to 2026-11-20 (report of 3 pages) | fundamental | `T-20261121-sp100-week-attribution` (done) | now (at the gate; waits for the go-ahead of the person) |
| E2.S2 The parts that the report leaves open | fundamental | `T-20261121-premium-company-part` → `T-20261121-rates-balance-sheet` | now, next |
| E2.S3 The common part comes from Economics, not from the prices | economics | `T-20261121-economics-view-engine` (done) (needs the SPF loader, pull request 160) → `T-20261121-economics-premium-macro` (done) → `T-20261121-economics-jst-design` (done) | now |
| E2.S4 The study is engine code, not a script | fundamental | `T-20261121-dcf-engine-integration` | closed 2026-12-22 |
| E2.S5 The AI build-out: its financing and its limits (a report of 1 to 2 pages for the person) | economics (fundamental gives the filing numbers) | the ticket of the Head of Economics (2026-11-23) | now |
| E2.S6 Why a fund or a sector is at its level: one-page answers for the person (first: URA, 2026-11-23) | economics (fundamental gives the implied numbers) | the ticket of the Head of Economics | now |

## E3. Value each type of company

Decision: which companies the person can trust the model for. Ends when: each company class has a model or
a recorded reason for no model, and each report that the person uses passed the four-step review.

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E3.S1 Models for the classes that the cash-flow model does not fit | fundamental | `T-20261119-evaluator-bank` → `T-20261120-evaluator-utility` → `T-20261119-evaluator-insurer` → `T-20261119-evaluator-reit` → `T-20261121-evaluator-captive-finance` → `T-20261119-evaluator-other-classes` (the fund look-through is in E3.S5) | next |
| E3.S2 The judgments of the ticker models become rules | fundamental | `T-20261121-dcf-engine-from-tickers` (closed) → `T-20261222-base-revenue-four-quarters` | now |
| E3.S3 Ticker reports | fundamental | `T-20261025-ibm-q2-grading`, `T-20261119-duol-depth` (a decision of the person), `T-20261025-orcl-frontier-run` | next |
| E3.S4 Old tickets | fundamental | `T-20261119-engine-fixed-answer-tests` (names Pytest; the repo has no Python), `T-20261025-v3-reproducibility-drift` (names a Python module) | old |
| E3.S5 Value what a fund holds: remove the limits of the URA page (owner word 2026-11-23) | technology (data), fundamental (models) | dated fund holdings from the SEC form N-PORT → a scout of which holdings our SEC data can read (foreign filers) → the uranium prices and the physical trust in the store → a design of a value model for a miner → `T-20261119-evaluator-etf-fund` (the look-through) | now (the small parts), next (after the token reset) |
| E3.S6 Two values for each stock: the internal value (lower bound) and a mark-to-market value (upper bound), with one page for a price request (owner word 2026-11-27 and 2026-11-28) | fundamental (technology: the debt fault and the weekly run; quality: the rule of section 6) | `T-20261127-current-debt-two-times` → a fixed design page with its size → the correction from T1 → the command for both values → the weekly automatic run of the market premium → a test of the band against later returns, `T-20261130-two-values-test` | now (the design page and the debt fault) |

## E4. Trade options and arbitrage from the quant models

Decision: which quant strategy gets paper orders, then real money. Ends when: one strategy passed its gates,
ran on paper under the controls of `docs/QUALITY-STANDARDS.md` section 8, and the person decided on it.
State: alpha-1 stopped at gate 1. Two paper sleeves run a test rule with no edge (rows G2 and S2, a test of the machine); the stock sleeve from the DCF values waits for its first fills (row S3).

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E4.S1 The algo engine runs each day | quant | pull request 131 (`fa algo`; waits for the live run of the person, 2026-11-23) → the continuous option capture (a part of `T-20261121-arb-invariants`) → `T-20261121-algo-host-gcp` (technology) → `T-20261121-algo-paper-orders` (done), `T-20261203-alpaca-403-kind` | hold |
| E4.S2 Checks of prices that must agree | quant | the arbitrage register (`T-20261121-arb-invariants`, in progress). `T-20261120-arb-3-index-parity-box` and `T-20261120-arb-4-futures-basis` are closed with no build (no exchange quotes) | now |
| E4.S3 Volatility models | quant | `T-20261120-vol-2-sabr-localvol` (the SVI part; the bot leg prices need it), `T-20261120-vol-3-bergomi-2f`, `T-20261120-vol-4-rough-bergomi`, `T-20261120-vol-5-quintic-pdv`, `T-20261120-vol-6-joint-spx-vix` | next |
| E4.S4 The studies are engine code, and their defects are closed | quant | `T-20261121-quant-engine-integration` with its builds (`T-20261121-trade-grids`, `T-20261121-recon-lasting`, `T-20261121-selftest-golden`, on their branches), `T-20261121-quant-doc-findings` (done) (B1 to B4 before a new bot result) | now, next |
| E4.S5 Paper desk | owner | `T-20261120-paper-desk` (decision 1 is decided: the Alpaca paper account), `T-20261119-options-paper-test`, `T-20261121-paper-alpaca-chain` (the chain source after the Cboe stop) | hold (no strategy passed) |
| E4.S6 The option insurer: write option premium as an insurance company does, with pricing, reserves, capital, reinsurance and insurer reports (owner word 2026-11-30) | quant (quality: the capital and reserving standard and the envelope; economics: the catastrophe scenarios) | the findings B1 to B4 of the option pricer → the design page, fixed before any backtest (2026-12-04) → the envelope change for one put credit spread on SPY (manual gate) → the backtest on the harness with the crash periods → a paper sleeve with insurer reports, `T-20261222-insurer-backtest`, `T-20261222-insurer-order-code` (S4), `T-20261222-insurer-hold-entry`, `T-20261222-insurer-hedged-entry` | stopped 2026-12-22 (Head of Staff; the test is a FAIL) |
<<<<<<< HEAD
| E4.S7 The firm on paper: sleeves in the envelope, the automatic gate, one scorecard against a benchmark, read dates at 3 and 6 months (owner words 2026-11-30) | quant (quality: the automatic gate and the evaluation rule; technology: the backtest harness, story E1.S2; fundamental: the rule of the DCF sleeve) | the first paper order (2026-11-30) → the admission by code and the daily report with the scorecard → the evaluation rule → sleeve 2 (one SPY option) → sleeve 3 (stocks from the DCF values, a forward test), `T-20261222-march-targets-build`, `T-20261201-s3-dcf-sleeve-orders`, `T-20261204-start-day-cash-flow`, `T-20261205-targets-request-budget`, `T-20261207-firing-texts-in-repo`, `T-20261208-targets-alert-at-day-end`, `T-20261208-report-old-targets-files`, `T-20261208-day-cf-partial-journal`, `T-20261208-alpaca-symbol-edge`, `T-20261208-held-closes-first`, `T-20261208-one-sided-quote-blocks-day`, `T-20261208-journal-replace-chain`, `T-20261216-sleeve-stop-held-day`, `T-20261222-sleeve-start-safe`, `T-20261222-own-sleeve-gross`, `T-20261222-queue-candidates` (done), `T-20261222-breadth` (done), `T-20261222-live-records` (done), `T-20261222-net-issues-entry`, `T-20261223-research-niches` | now |
=======
| E4.S7 The firm on paper: sleeves in the envelope, the automatic gate, one scorecard against a benchmark, read dates at 3 and 6 months (owner words 2026-11-30) | quant (quality: the automatic gate and the evaluation rule; technology: the backtest harness, story E1.S2; fundamental: the rule of the DCF sleeve) | the first paper order (2026-11-30) → the admission by code and the daily report with the scorecard → the evaluation rule → sleeve 2 (one SPY option) → sleeve 3 (stocks from the DCF values, a forward test), `T-20261222-march-targets-build`, `T-20261201-s3-dcf-sleeve-orders`, `T-20261204-start-day-cash-flow`, `T-20261205-targets-request-budget`, `T-20261207-firing-texts-in-repo`, `T-20261208-targets-alert-at-day-end`, `T-20261208-report-old-targets-files`, `T-20261208-day-cf-partial-journal`, `T-20261208-alpaca-symbol-edge`, `T-20261208-held-closes-first`, `T-20261208-one-sided-quote-blocks-day`, `T-20261208-journal-replace-chain`, `T-20261216-sleeve-stop-held-day`, `T-20261222-sleeve-start-safe`, `T-20261222-own-sleeve-gross`, `T-20261222-queue-candidates` (done), `T-20261222-breadth` (done), `T-20261222-live-records` (done), `T-20261223-base-sleeve` | now |
>>>>>>> origin/main

Wait list (no check and no strategy needs them now; each ticket says so): `vol-3-bergomi-2f`,
`vol-4-rough-bergomi`, `vol-5-quintic-pdv`, `vol-6-joint-spx-vix`. They start when a strategy or a check
names them.

## E5. Data that is correct and available

Decision: none direct; each other epic reads this data. Ends when: the audit has no open defect on the
S&P 100, and each head runs its checks from the store with no network.

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E5.S1 The store has no known defect | technology | `T-20261121-data-audit` (done) → `T-20261121-revenue-old-tags` (on its branch), `T-20261121-share-count-scale-guard`, `T-20261121-missing-price-files`, `T-20261125-bwxt-lease-scale`, `T-20261119-filing-values-in-variables`, `T-20261130-dual-class-shares`, `T-20261130-fiscal-year-label-5253`, `T-20261121-rates-append-dup` (quant; fix on its branch) | now |
| E5.S2 Each source is permitted | technology | `T-20261121-cboe-off` (done), `T-20261121-fred-local` → `T-20261222-alpaca-own-key` (merlan1996), `T-20261121-economics-data`, `T-20261222-estimates-source`, `T-20261125-edinet-reader` (parked), `T-20261121-daily-history` (done) | now |
| E5.S3 Work with no network | technology | `T-20261121-cache-only-switch`, `T-20261120-store-arb-data-rest` (done, not built), `T-20261120-sync-chains` (parked) | next |
| E5.S4 Live view | technology | `T-20261119-live-data-stream` | next (last) |

## E6. Controls

Decision: the person can trust a number and the repo is safe to show. Ends when: each model has its
documents, the order code passed its gate, and the public repo has no private file in its history.

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E6.S1 Each model has its documents | each head for its models; quality is the gate | `T-20261120-model-docs-backlog` (the list of what is missing; each head marks its rows) | now |
| E6.S2 The gates are repeatable | quality | `fa selftest golden` (row 25 of `T-20261121-quant-engine-integration`; Quant builds) → the mutation-test script (row 26), `T-20261025-bridge-per-ticker-rule` | next |
| E6.S3 Work of the person | owner | `T-20261120-owner-first-run`, `T-20261120-delete-merged-branches` → `T-20261025-keep-private-frameworks-out-of-the-public-repo` | waits for the person |
| E6.S4 Controls of orders and of data terms | quality (technology for the terms) | the gate "Order code (paper only)" before the first order (controls 0 to 8), a terms line for each source in `docs/DATA-SOURCES.md` | now (no ticket yet) |
| E6.S5 The rules are checked by a script, not by memory | technology (the Head of Staff reads the output) | `T-20261121-board-check` (done; run `fa board check`) → `T-20261121-usage-log` → `T-20261121-token-calculator` (on hold: needs the data); also this page: `T-20261121-board-epics` (done) (staff) | next |
| E6.S6 The refactoring of the code base (owner words 2026-12-02 and 2026-12-05; chain row RF; plan `docs/research/refactor-evidence-2026-12-02.md`) | technology; quality is the gate | `T-20261202-rf-stage-1` → `T-20261202-rf-stage-2` → `T-20261206-score-walk-cfg-test` → `T-20261206-helper-rule-differences`; stages 3 and 4 have no ticket yet | now |

To close (the Head of Quality and Risk reported them done or replaced on 2026-11-21; the files are still
open on `main`): `T-20261121-nvda-assumption-records`, `T-20261120-agent-teams-first-run`,
`T-20261025-p1-validators-redteam`.

## E7. A macro model that we operate and calibrate

Owner word 2026-12-05: "We need a macro model for things like this that we can operate/calibrate to the real market
and real world economy. Not right now, but on the board as an epic." ("Things like this": why a commodity price or a
fund moves, and what range to expect; the questions of that day were on the uranium price.)

Decision: what moves a price that the person cares about (a commodity, a fund, a sector, the rates), and which range
to expect. Ends when: one command gives, for a named list of series, the drivers with their measured effect, a range
for the next periods that is calibrated to the history and to the market prices of the day, and the result of the
test of these ranges on data that the calibration did not use. State 2026-12-22 (owner word: "We also need our macro model up and running too"): the design is frozen (record R1, PR 534) and the range engine runs (`fa macro ranges`, PR 537; run of record PR 540: URA is calibrated; gold, uranium and GLD are not). Open: the readers (S2), the two signals (S5), the state of the economy (S3) and the commodity blocks (S4); S3 and S4 answer the first questions of the owner (the drivers with their measured effect). State: **now** (2026-12-06): the heads of `merlan1996`
build it (word of merlan1996, with the same weight as the owner for this epic; `chiefs/merlan1996/staff/RECORD.md`).
First version: gold and uranium, 1-month ranges, and two paper-only signals on GLD and URA (the range against the
option market, and direction), each with a test fixed in the design page. It starts with the design page; the page
has the fields of the A1 entry form, so it does not wait for A1.

What exists and is used again: the rates and curves (`fa rates`), the regimes and event days (X1), the crash lines
(X2), the variance margin (X3, X4), the driver test of two funds (`fa macro fund-drivers`), the price paths of the
miner model (A-042: no drift, volatility 0.30 a year), the weekly market premium (D6). What failed and is a limit:
the long-run premium score (JST, 2026-11-30) and the blind test of the stock model (M6): the model gives explanations
and ranges, and it claims no direction before a test shows one.

| Story | Lead | Tickets, in order | Mark |
|---|---|---|---|
| E7.S1 The design page: the list of questions and series, the variables of the economy (growth, inflation, policy rate, real yields, dollar, credit spread, energy), what "calibrated" means for each, and the test with its power, fixed before the build | economics; quality is the gate | `T-20261206-e7-design-page` (merlan1996) | now |
| E7.S2 The series are in the store, from free official sources with their terms checked, and the store run keeps them up to date | technology | `T-20261123-commodity-series` (done) → `T-20261214-e7-loaders` → `T-20261222-e7-monthly-run` | now |
| E7.S3 The state of the economy from the data, and what the market prices of the day imply (the curve, the inflation gap, the premium); one command, a page with sources | economics (proposal of the Head of Staff, 2026-12-22: `louellet-git` builds it, after the split is agreed with `merlan1996`) | no ticket yet | next: the two Heads of Economics agree the split first |
| E7.S4 Commodity blocks, uranium and gold first: the supply and demand facts as data, the price range, the link to the funds and the miners | economics, fundamental | no ticket yet | next, after S3 |
| E7.S5 The test: the ranges and the driver effects on years that the calibration did not use; then scenarios as inputs of the valuation engines and of the stress dates of the sleeves | quality is the gate; economics, quant | `T-20261214-e7-signals` | now (signal B first) |
| E7.S6 The supply map (owner word 2026-12-22: "which countries, which cities within which countries, which mines, ideally we trace kg's moving. Across commodities and items in general"): for one commodity, the way from the mine to the buyer (country, site, mine and operator, refinery, route), the flows in kg by month between countries by HS code, a dated list of supply and policy events, and a test of which of these moved the price; cobalt is the pilot; the page says where free data stops (no purchase of data) | economics (`louellet-git`); technology for the readers; fundamental for mine-level facts; quality is the gate | design page on main (pull request 594, `analysis/macro/2026-12-22-e7-supply-map-design.md`); the tickets of the build come from economics and technology | done as a pilot, 2026-12-22: the cobalt page with its two tables (`analysis/macro/2026-12-22-cobalt-supply-map.md`, pull request 603) and the entry list of the event test. Not built: the readers and the test code (the trade data answers with no key; only 1 of 4 episodes was not seen, and a verdict needs 3). Next: a look in March 2027 or at a new act; a second commodity only on the word of the owner |

## Order across the epics: the chain

Owner word 2026-11-30: "Don't operate in terms of dates for certain items, operate in terms of when one
deliverable met proceed to next". So the order is a chain of deliverables, not a calendar. Rules:
- A deliverable is met when its condition in the table is true: on main, its gate passed, and the real
  command ran (the smoke test). Then its head starts the next one at once and asks nobody.
- A head that is blocked takes its next item that is not blocked, and says what blocks the first.
- A time appears only where time is the thing that is measured (a paper record needs trading days). It is
  written as a count, not as a date.
- The token limit is a fact of the platform, not a plan: a head that the limit stops says where it stopped.

**Table: the chain.** See the column "Opens": it says what can start when the row is met.

| Id | Deliverable | Met when | Head | Needs | Opens |
|---|---|---|---|---|---|
| D1 | The store updates itself each market day (public sets) | done 2026-11-30 | technology | - | D3 |
| D2 | The store is private | done 2026-11-30 (the owner set it; Technology read it private) | **owner** (no agent can) | - | D3, D4, D5, D6, V6 |
| D3 | Daily closes and estimates in the store | a run adds the closes of the day for both lists. State 2026-12-22: the Nasdaq site refuses our client; the store has the closes to 2026-12-16 and the estimates to 2026-12-12 at best. Decision of the Head of Staff: a later close is read from Alpaca at run time and is not stored (the Alpaca terms give no permission for a stored copy or a second reader); the estimates have no source now (ticket `T-20261222-price-source-stop`) | technology | D2 | V6, the weekly premium |
| D4 | Option bid and ask quotes saved each day | the store has quotes for 20 market days | technology | D2 | spreads in the backtest (the real trade prices from February 2024 come from the Alpaca data API at run time, with no need of the store) |
| D5 | A permanent log of the paper orders | the daily report writes to the store | technology, quant | D2 | counts of clean days as a rule |
| D6 | The market premium as a weekly series | the run writes one row for a new Friday | technology | D3 | the market gauge |
| B1 | Backtest fairness with the data we have, and the risk outputs | done 2026-11-30 (PR 315, PR 316) | technology | - | B2 |
| B2 | The signal panel, computed once and cached | done 2026-11-30 (PR 339): the panel builds in 230 s one time; a monthly backtest goes from 60.0 s to 1.86 s with the same output | technology | B1 | S3b, the trade rules |
| B3 | One report and one run log for all strategies | a strategy of each kind gives the same report form; the admission can read it | technology | B2 | S1b, I4 |
| M1 | The universe of the calibration and of the test is every listed company with SEC filings on each date, with the ones that failed or were bought (owner word 2026-11-30: all stocks, no survivor bias); total returns to the last price; the index members of each date are one group | the count by year is written (done 2026-11-30: about 5,800 to 7,900 filers a year; 5,339 of the 6,799 filers of 2004 are gone; the store has no gone filer and no price before 2016-11); met when the panel holds the gone filers with their facts, the prices that a free source with permitted terms gives, and the exit reason, and each report names the hole that stays | technology | B2 | M2 |
| M2 | One walk-forward command for the automatic model: calibrate to year Y, score the years after Y, one report page; a scheduled run with no agent | done 2026-12-01 (PR 382, `analysis/priors/walkforward_record_2026-12-01.md`; 166 s, token cost 0): TOTAL FAIL on the seen cuts 2017 to 2023 (not blind, the names of today); the decisive blind table needs M1 and M3; open: the power study of the test | fundamental, technology | M1, B2 | S3, the evidence beside T1 |
| M3 | Company data before 2009 from the free SEC archive, read by a program (no purchase: owner word 2026-11-30) | a sample of about 20 companies shows the years reached and the error on the overlap years; then the paced run for the members of each date | technology | - | M2 on the longer history |
| M4 | A long-history check of the signal class on free sorted portfolios (cash flow to price, earnings to price; from about 1951) | done 2026-11-30 (PR 354, `analysis/macro/2026-11-30-value-history.md`): a positive long-run spread, and 2017 to 2025 among its weakest windows | economics | X1 | the reading of M2 and of T1 |
| M5 | Evidence on the exit of a company: the return from the last price to the exit and the base rate, by exit reason, from published studies | done 2026-11-30 (PR 359, `analysis/macro/2026-11-30-delisting-returns.md`): bought about +2%, exit for cause about -30% (-42% severe); M2 takes it through its gate | economics | - | M2 |
| X1 | Regimes, event days and the catastrophe set as data | done 2026-11-30 (PR 301, PR 312) | economics | - | B3 reports by regime, I2 |
| X2 | The crash lines: what each asset class did in the equity crashes | done 2026-11-30 (PR 317) | economics | X1 | I1 |
| X3 | The variance margin of the S&P 500: implied against realised volatility | done 2026-11-30 (PR 319) | economics | - | I1, I4 |
| X4 | The variance margin of other lines (a second index, sectors, other asset classes) | done 2026-11-30 (PR 322): a second equity index gives little diversification; a local run for gold and oil waits for the store access of Economics; the Cboe index files are in no shared store and give no new public value (decision of Quality and Risk, 2026-11-30) | economics | X3 | I1 |
| G1 | The order code is verified for the cloud task | done 2026-11-30 | quality | - | G2 |
| G2 | The first paper order | done 2026-11-30: the broker shows the fills (buy and sell of 1 SPY share); the daily task exists | quant | G1 | G3 |
| G3 | Admission by code, the envelope as data, the daily report with the scorecard | done 2026-11-30 (PR 367): the report prints PASS or BREACH and the benchmark line; the engine follows the fills of the broker | quant, quality | G2 | S2, S3, S4 |
| G4 | The evaluation rule | done 2026-11-30 (PR 298, PR 303): what "better than the benchmark" means, the size of the record for each read, what each result does | quality | - | S2, S3, S4 |
| G5 | Sleeves run at the same time on one account (state, stop file and journal by sleeve; one shared request budget; a sleeve ledger against the broker position) | done 2026-11-30 (PR 385): each sleeve has its ledger, cap, size and stops, with an account stop on the sum; no time slot | quant, quality | G3 | S3, S4, S5 |
| Q1 | The option pricer has no known fault | done 2026-11-30 (PR 334): the findings B1 to B4 are closed with tests; the leaderboard is old until its rerun (B9) | quant | - | S1b, S2, I1 |
| S2 | Sleeve 2: one SPY option | done 2026-12-03: admitted by code; the first fill is at the broker (buy 1 SPY 760 call of 2026-12-24 at 1.92 USD) | quant | G3, G4, Q1 | - |
| S3a | The fixed rule of the DCF stock sleeve | done 2026-11-30 (PR 314) | fundamental | - | S3b |
| S3b | The backtest report of that rule | done 2026-12-01 (PR 381, `analysis/priors/sleeve_backtest_2026-11-30.md`): a description in sample, not a test; excess +8.27% a year against the date-matched equal weight (an upper value, survivor bias), deflated Sharpe probability 0.757 (below 0.95) | fundamental, technology | S3a, B2 | S3 |
| S3 | Sleeve 3: stocks from the DCF values (a forward test) | done 2026-12-08: admitted by code; the first fills are at the broker (8 of the 20 names on the first day, about 1,000 USD each; the build goes on inside the days of the rule) | quant | S3b, G3, G4 | - |
| I1 | The design page of the option insurer: the book (index, sectors, single companies, tenors as a ladder, strikes), its size at the design capital, and the loss with all equity lines hit together | done 2026-11-30 (PR 336, `docs/models/option-insurer-design.md`); its gate is open | quant | Q1 | I2, I4 |
| I2 | The capital and reserving standards, the risk appetite | done 2026-11-30 (PR 327, `docs/QUALITY-STANDARDS.md` section 9); the owner sets the R floor before I5 | quality | I1, X1 | I3 |
| I3 | The envelope permits one put credit spread (1 contract, both legs in one order, a fixed largest loss) | decided 2026-11-30: yes with conditions (control 6f, PR 309); in force when the spread code passed its gate, the envelope is in force and the Alpaca terms are noted | quality | - | the first policy, I4 |
| I4 | The backtest of the insurer: real option prices from 2024, model prices for the older crashes (labelled) | done 2026-12-22 as a measurement with no verdict on the edge (PR 566, `analysis/options/2026-12-22-insurer-measurement.md`; power 0.22): one SPY put credit spread under control 6f lost 8.4 USD a spread after costs (premium 124.8, claims 108.6, costs 24.6; 490 spreads, model prices); the model overstates the credit by about 15 USD against the Alpaca bars. This first policy tests the order pipe; it is not income. The entry held to the expiry was refused (low power). The test after the SPY share, done 2026-12-22: FAIL, -23.9 USD a spread against a target of 44.7 (`analysis/options/2026-12-22-insurer-hedged-result.md`) | quant | I1, I3, B3, X1 | S4 |
| S4 | Sleeve 4: the insurer on paper, with insurer reports | admitted by code; the first policy is written. STOPPED 2026-12-22 (decision of the Head of Staff under the owner word of that day): the one registered test of the insurer failed (PR 590, `analysis/options/2026-12-22-insurer-hedged-result.md`: -23.9 USD a spread against a target of +44.7); the owner can open the row again; PR 585 (the decision logic) is closed with no merge and its branch stays | quant | I2, I4, G3, G4 | - |
| I5 | The envelope permits the book: more underlyings and more contracts, inside the capital standard | the manual gate of Quality and Risk decided. STOPPED 2026-12-22 (decision of the Head of Staff under the owner word of that day): the one registered test of the insurer failed (PR 590, `analysis/options/2026-12-22-insurer-hedged-result.md`: -23.9 USD a spread against a target of +44.7); the owner can open the row again | quality | I2, I4, the first policy ran | S5 |
| S5 | The insurer's book on paper at the design capital | admitted by code; policies on more than one line. STOPPED 2026-12-22 (decision of the Head of Staff under the owner word of that day): the one registered test of the insurer failed (PR 590, `analysis/options/2026-12-22-insurer-hedged-result.md`: -23.9 USD a spread against a target of +44.7); the owner can open the row again | quant | I5 | R, then the question of real money to the owner |
| S1b | A real strategy in sleeve 1 | a hypothesis file, a backtest report, admitted by code | quant | Q1, B3 | - |
| V1 | The miner model (NexGen first) | done 2026-11-30 (PR 313) | fundamental | - | the look-through of URA (E3.S5) |
| V2 | The low end of the free cash flow range | done 2026-11-30 (PR 325): the test of record is unchanged; a labelled diagnostic row and the "large acquirer" warning | fundamental | V1 | T1, the width |
| V3 | A value for the utilities | done 2026-11-30 (PR 333) as a labelled screen: 15 companies get a value; check U3 failed (the projected book equity is not validated), so no value is for a decision | fundamental | V2 | E3.S1 next class |
| V4 | The premium of our own model | done 2026-11-30 (PR 305): the premium stays at 4.41% | economics, fundamental | - | the level of each internal value |
| V5 | The trade rules of the trade-level backtest | done 2026-12-01 (PR 388, `analysis/priors/trade_walkforward_2026-12-01.md`): total FAIL, no rule of the grid of 144 goes to a sleeve; the tools stay for the next hypothesis | fundamental | B2, V3 | E1.S1 |
| V6 | A price page on the last close | done 2026-12-01 (PR 389, `analysis/IBM/price_2026-11-25.md`, with the plain-word template of `fa dcf price`); made again when the store has a newer close | fundamental | D3 | each later price request |
| M6 | The blind test of the model on SEC filers with the ones that left (design version 6, frozen 2026-12-02, PR 439: `analysis/priors/walk_forward_design_v6_2026-12-02.md`; target 2.0% a year for the top fifth, set by the rule of the Head of Staff under the owner word of 2026-12-02; free price proxy from the 10-K cover) | done 2026-12-03 (PR 444, `analysis/priors/v6_blind_read_2026-12-03.md`): TOTAL FAIL: V1 fails (mean rank correlation +0.053; Newey-West t 2.075 against 4.871), B fails (6 of 24 cells); power 85.5% at the target; the fail sentence at s90 0.083 | technology, fundamental, quality | M2, the float proxy | S3, the evidence beside T1 |
| A1 | The idea queue: each idea enters with a short entry made before any run (the reason that an edge can exist and who pays for it, the target edge from a decision rule, the power of the test on the data that we have, the cost of the test); the queue is in the order of the expected value for each unit of cost, and one trial count covers all families | the entry form is in `trading/hypotheses/README.md`, a hypothesis run without a power line is refused, and three ideas went through the queue to a verdict. State 2026-12-22: the form and the refusal are on main (PR 560; refused below a power of 0.5, a warning below 0.8); no idea has a verdict yet; one idea was refused at entry (the month turn on small companies, power 27% to 32%) | quality, quant, fundamental | M6, RF stage 1 | the next sleeves |
| X5 | The design page of the macro model (epic E7, story S1) | done 2026-12-13: the page is on main (PR 512) and frozen as record R1 (PR 534); the range engine and its run of record followed (PR 537, PR 540) | economics, quality (the heads of merlan1996) | - (the page has the fields of the A1 entry form) | E7.S2 to E7.S5 |
| RF | A refactoring of the code base for the work that comes next (owner word 2026-12-02) | the plan page passed its gate (where the code costs us, the stages by value); each stage is merged with no change of a number of record. State 2026-12-06: stage 1 (PR 488), stage 2 (PR 490, 491, 492) and stage 2b (PR 493) are merged with their proofs; the guard-walk fix and the longer exclude list come after the weekly reset; stages 3 and 4 wait for condition 4 of the gate (the stock sleeve has finished its first build) | technology, quality | - | each later build |
| R | The read of a sleeve | the record has the size that G4 names | quality | the sleeve | stop, continue, or the question of real money to the owner |
| T1 | The blind score of the frozen forecasts | the fiscal 2026 reports are in the store | fundamental | time | "No trades until T1 passes" for any claim that the model is proven |

How it fits: D and B are the ground; G is the permission; S and I are what trades; V makes the values better;
R and T1 are the evidence. Real money is not in the chain: it is a decision of the owner after a read, with
a review of the same weight (`docs/QUALITY-STANDARDS.md`, section 8).

How a head reads its own token use: `fa usage show --week` in its own session, or `get_session` with no
session id (`usage.cost_usd`). The weekly limit resets each Wednesday at 16:00 UTC. A share is not a stop.
